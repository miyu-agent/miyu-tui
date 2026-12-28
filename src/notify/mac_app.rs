//! macOS 上经 Miyu.app 弹通知（蓝图 `tui.md`「系统通知」第 9 条）：`osascript` 的通知记在「脚本编辑器」名下，装了 Miyu.app 的由
//! 它的托盘程序弹，图标、名字、点击都算在 Miyu 名下。应用包怎么认在 `bundle.rs`，一条怎么交、怎么算交到了在 `helper.rs`；这里管
//! 排队、退回和收工：
//! - 一个后台线程照先后一条一条交，界面不等。没有应用包的、没交成的退回 `osascript`，同一条只弹一遍。
//! - 一条一直没回应的，排在它后面、已经在等的几条直接退回，不一条条再等满时限。
//! - 交到了的程序留着等人点，不结束它，退了收尸；留着的满 [`LINGER`] 个时，再来的退回，等有退了的再经它弹。
//! - 界面退出（[`MacApp`] 丢掉）时不等；[`settle`] 在终端还原以后等排着的交完，等着人点的不结束。
//!
//! 除了 [`MacApp::here`] 里认平台的那一句，都和平台无关，在 Linux 上用假程序测。

mod bundle;
mod helper;

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use helper::{Lingering, Outcome, Request};

/// 一条最多等多久说交到了。
const ANSWER: Duration = Duration::from_secs(5);
/// 交到了、还在等人点的程序最多留几个。
const LINGER: usize = 16;
/// 界面退出以后这么久还没轮到的，不再试应用包，直接退回。
const GRACE: Duration = Duration::from_secs(2);
/// 等退回的 `osascript` 时，隔多久看一次界面是不是在退出。
const LOOK: Duration = Duration::from_millis(50);
/// 退出时还没跑完的 `osascript` 一共再等多久：刚起来就跟着终端的挂断信号没了的，那一条就丢了。
const LAST: Duration = Duration::from_secs(1);
/// 退出以前最多等多久：[`GRACE`] 里轮到的最后一条等满，加上 [`LAST`]，留一点余地。
const SETTLE: Duration = Duration::from_secs(9);

/// 标题、正文各最多这么多字节：再长的一条放不进 `osascript` 的参数，退回时就丢了。
const TEXT_MAX: usize = 32 * 1024;

/// 去哪找应用包、退回用什么。
#[derive(Debug, Clone)]
struct Setup {
    /// 应用包（`*.app`），照先后找。
    apps: Vec<PathBuf>,
    /// 点了跳回哪个终端：它的应用编号。
    activate: Option<String>,
    /// 退回用的 `osascript`。
    osascript: String,
    /// 一条最多等多久（[`ANSWER`]）。
    answer: Duration,
}

/// 一条通知。
#[derive(Debug)]
struct Notice {
    title: String,
    body: String,
    image: Option<PathBuf>,
    tag: String,
}

/// 经 Miyu.app 弹通知的那一头；后台线程第一条来了才起。
pub struct MacApp {
    setup: Setup,
    line: Option<Line>,
    /// 上一条的序号：一条一个 `tag`。
    next: u64,
}

/// 后台线程这一头。
struct Line {
    queue: Sender<Notice>,
    closing: Arc<OnceLock<Instant>>,
    /// 后台线程收工了：那一头丢掉。
    done: Receiver<()>,
}

/// 界面退出以后还在交的（[`settle`] 等它们）。
static LEAVING: Mutex<Vec<Receiver<()>>> = Mutex::new(Vec::new());

impl MacApp {
    /// 这台机器上的：只有 macOS 有。单元测试里没有。测具起的界面（设了 `MIYU_TUI_FAKES`）只认假程序目录里的应用包、不看装着的，放了
    /// 才有，不管哪个平台：这样在 Linux 上也能从头到尾测。
    pub fn here(var: &impl Fn(&str) -> Option<String>) -> Option<Self> {
        if cfg!(test) {
            return None;
        }
        let apps = match std::env::var_os("MIYU_TUI_FAKES") {
            Some(fakes) => {
                let app = PathBuf::from(fakes).join("Miyu.app");
                if !app.is_dir() {
                    return None;
                }
                vec![app]
            }
            None if cfg!(target_os = "macos") => {
                let home = var("HOME").filter(|h| !h.is_empty()).map(PathBuf::from);
                let exe = std::env::current_exe().ok();
                bundle::places(exe.as_deref(), home.as_deref())
            }
            None => return None,
        };
        Some(Self::new(Setup {
            apps,
            activate: var("__CFBundleIdentifier"),
            osascript: "osascript".into(),
            answer: ANSWER,
        }))
    }

    fn new(setup: Setup) -> Self {
        Self {
            setup,
            line: None,
            next: 0,
        }
    }

    /// 弹一条，不等。`tag` 在托盘的日志里认是哪一条，带会话的写会话。
    pub fn show(&mut self, title: &str, body: &str, image: Option<PathBuf>, session: Option<&str>) {
        self.next += 1;
        let mut tag = format!("miyu-{}-{}", std::process::id(), self.next);
        if let Some(session) = session {
            tag = format!("{tag}-{session}");
        }
        let notice = Notice {
            title: helper::within(title, TEXT_MAX).to_string(),
            body: helper::within(body, TEXT_MAX).to_string(),
            image,
            tag,
        };
        self.setup.check();
        if self.line.is_none() {
            self.line = Line::start(&self.setup);
        }
        // 线程起不来、没了的，这一条直接退回。
        let left = match &self.line {
            Some(line) => line.queue.send(notice).err().map(|e| e.0),
            None => Some(notice),
        };
        if let Some(notice) = left {
            drop(self.setup.fall_back(&notice));
        }
    }

    /// 不再有新的了：交回收工的那一头。一条都没弹过的是 `None`。
    fn close(&mut self) -> Option<Receiver<()>> {
        let line = self.line.take()?;
        line.closing.get_or_init(Instant::now);
        Some(line.done)
    }
}

impl Drop for MacApp {
    /// 界面退出：不在这里等（终端还没还原），记下来给 [`settle`]。
    fn drop(&mut self) {
        if let Some(done) = self.close() {
            LEAVING
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(done);
        }
    }
}

/// 进程退出以前、终端还原以后叫：等还没交完的通知，最多 [`SETTLE`]。没有的马上回来。
fn settle() {
    let leaving = std::mem::take(&mut *LEAVING.lock().unwrap_or_else(PoisonError::into_inner));
    if leaving.is_empty() {
        return;
    }
    // 终端已经还给 shell 了：等的时候敲的字归它，来的信号也不再还原一遍。
    crate::quit_signals::restored();
    crate::reader::stop_all();
    let until = Instant::now() + SETTLE;
    for done in leaving {
        wait(&done, until.saturating_duration_since(Instant::now()));
    }
}

/// 界面跑完了、终端还原了：[`settle`] 以后原样交回它的结果（`main.rs` 两个入口用）。
pub fn settled<T>(result: T) -> T {
    settle();
    result
}

/// 等那一头收工（丢掉），最多 `limit`。
fn wait(done: &Receiver<()>, limit: Duration) {
    // 只会等到「那一头没了」或者「到点了」，两样都是不用再等。
    if done.recv_timeout(limit).is_ok() {}
}

impl Line {
    fn start(setup: &Setup) -> Option<Self> {
        let (queue, notices) = channel();
        let (finished, done) = channel::<()>();
        let closing = Arc::new(OnceLock::new());
        let (setup, seen) = (setup.clone(), Arc::clone(&closing));
        std::thread::Builder::new()
            .name("notify".into())
            .spawn(move || {
                work(&setup, &notices, &seen);
                drop(finished);
            })
            .ok()?;
        Some(Self {
            queue,
            closing,
            done,
        })
    }
}

/// 后台线程：照先后一条一条交，交不成的退回；那一头丢掉、排着的都办完就收工。
fn work(setup: &Setup, notices: &Receiver<Notice>, closing: &OnceLock<Instant>) {
    let mut lingering = Lingering::new(LINGER);
    // 退回的也一条一条来（不一下子起一堆 `osascript`）；界面在退出（等着等着退出的也算）就先都发出去，最后一起等。
    let mut last = Vec::new();
    let mut fall_back = |notice: &Notice| {
        if let Some(done) = setup.fall_back(notice) {
            let until = Instant::now() + setup.answer;
            let running = || done.recv_timeout(LOOK) == Err(RecvTimeoutError::Timeout);
            while closing.get().is_none() && Instant::now() < until && running() {}
            if closing.get().is_some() {
                last.push(done);
            }
        }
    };
    while let Ok(notice) = notices.recv() {
        let late = closing.get().is_some_and(|at| at.elapsed() >= GRACE);
        let outcome = if late || lingering.full() {
            Outcome::Refused
        } else {
            setup.deliver(&notice)
        };
        match outcome {
            Outcome::Shown(running) => lingering.keep(running),
            Outcome::Refused => fall_back(&notice),
            Outcome::Silent => {
                fall_back(&notice);
                notices.try_iter().for_each(|n| fall_back(&n));
            }
        }
    }
    let until = Instant::now() + LAST;
    for done in last {
        wait(&done, until.saturating_duration_since(Instant::now()));
    }
}

impl Setup {
    /// 测试里：要拉起的在交给后台线程以前就先查（`system::guard`），是真的当场崩在叫的这个线程里，测试跟着失败；崩在后台线程里
    /// 测试不一定红。平常不查。
    fn check(&self) {
        if super::system::guarded() {
            let app = bundle::find(&self.apps).map(|p| p.display().to_string());
            for program in app.iter().chain([&self.osascript]) {
                super::system::guard(program);
            }
        }
    }

    /// 交给应用包。每一条都重新认一遍：用着用着装上、删掉、升级的都照当时的样子。
    fn deliver(&self, notice: &Notice) -> Outcome {
        let Some(program) = bundle::find(&self.apps) else {
            return Outcome::Refused;
        };
        let request = Request::new(
            (&notice.title, &notice.body),
            notice.image.as_deref(),
            self.activate.as_deref(),
            &notice.tag,
        );
        match request.encode() {
            Some(json) => helper::deliver(&program, json, self.answer),
            None => Outcome::Refused,
        }
    }

    /// 退回 `osascript`：交回它退出的那一头；拉不起来的是 `None`。
    fn fall_back(&self, notice: &Notice) -> Option<Receiver<()>> {
        super::system::start(
            &self.osascript,
            &super::system::osascript_args(&notice.title, &notice.body),
        )
    }
}

/// 单元测试用：指着假的应用包、假的 `osascript`。
#[cfg(all(test, unix))]
impl MacApp {
    pub fn fake(app: &std::path::Path, osascript: &std::path::Path, answer: Duration) -> Self {
        Self::new(Setup {
            apps: vec![app.to_path_buf()],
            activate: Some("com.apple.Terminal".into()),
            osascript: osascript.display().to_string(),
            answer,
        })
    }
}

#[cfg(all(test, unix))]
mod tests;
