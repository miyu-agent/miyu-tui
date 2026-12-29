//! 读按键的线程（蓝图 `tui.md`「她的回答：Markdown」第 10 条）：一直读终端的事件送进主循环；让出终端给编辑器时能
//! 停下，不跟编辑器抢键。没有事件时一直睡着，不定时醒来看要不要停（蓝图「空闲不醒」第 2 条）：照 crossterm
//! 的事件流等，要它停下时敲一下；扔掉事件流时 crossterm 用它自带的叫醒，让在等终端的那一下也收手。终端往输入里回的话
//! （OSC）不当按键，截下来另交（`reader/replies.rs`）；拆散成按键的鼠标上报认回鼠标（`reader/stray_mouse.rs`）；不发括号粘贴的
//! 终端粘进来的一串按键认成粘贴（`reader/burst.rs`）。

use std::future::poll_fn;
use std::io::ErrorKind;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use futures_core::Stream;
use ratatui::crossterm::event::{Event, EventStream, KeyCode, KeyEvent, KeyModifiers};
use tokio::sync::Notify;

mod burst;
#[cfg(target_os = "linux")]
mod hangup;
mod queued;
mod replies;
mod stray_mouse;
use burst::Burst;
pub use replies::Read;
use replies::Replies;
use stray_mouse::StrayMouse;

/// 起过的读按键的线程（[`stop_all`] 用）。
static READERS: Mutex<Vec<Reader>> = Mutex::new(Vec::new());

/// 界面收拾完了、进程还要再待一会儿（等通知交完）：读按键的都停下，这以后敲的字留给 shell。已经收工的不等。
pub fn stop_all() {
    let readers = std::mem::take(&mut *READERS.lock().unwrap_or_else(PoisonError::into_inner));
    readers.iter().for_each(Reader::pause);
}

/// 读按键的线程的开关。
#[derive(Clone, Default)]
pub struct Reader {
    /// 要它停下。
    paused: Arc<AtomicBool>,
    /// 要它停下、接着读时敲一下。
    knock: Arc<Notify>,
    /// 它停下了、收工了（不在读）。
    idle: Arc<AtomicBool>,
}

impl Reader {
    /// 起一个线程读终端的事件，交给 `send`；`send` 交回假（主循环不收了）或者终端读不了时收工。
    pub fn spawn(send: impl Fn(Read) -> bool + Send + 'static) -> Self {
        // 终端挂断了 crossterm 读不出来也不报错，原地空转：另起一条看挂断的（`reader/hangup.rs`）。
        #[cfg(target_os = "linux")]
        hangup::watch();
        let reader = Self::default();
        let (paused, knock, idle) = (
            reader.paused.clone(),
            reader.knock.clone(),
            reader.idle.clone(),
        );
        READERS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(reader.clone());
        thread::spawn(move || {
            // 只用来同时等两样（终端的事件、敲门），不带网络：没事时一直睡着。计时器只在攒着一串像回话的按键时等（`replies.rs`）。
            let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
                .enable_time()
                .build()
            else {
                idle.store(true, Ordering::Release);
                return;
            };
            runtime.block_on(async move {
                loop {
                    if paused.load(Ordering::Acquire) {
                        idle.store(true, Ordering::Release);
                        knock.notified().await;
                        continue;
                    }
                    idle.store(false, Ordering::Release);
                    if !read_until_knocked(&send, &knock).await {
                        // 收工了：要它停下的不用等。
                        idle.store(true, Ordering::Release);
                        return;
                    }
                }
            });
        });
        reader
    }

    /// 停下：等它不在读了才交回（最多等一秒）。
    pub fn pause(&self) {
        self.paused.store(true, Ordering::Release);
        self.knock.notify_one();
        let until = Instant::now() + Duration::from_secs(1);
        while !self.idle.load(Ordering::Acquire) && Instant::now() < until {
            thread::sleep(Duration::from_millis(5));
        }
    }

    /// 接着读。
    pub fn resume(&self) {
        self.paused.store(false, Ordering::Release);
        self.knock.notify_one();
    }
}

/// 读到有人敲门为止，交回真；`send` 不收了、终端读不了交回假。读到一个事件，同一次读进来、已经在 crossterm 手里的接着拿
/// （问一句还有没有，不等），一批一起认：拆散的鼠标上报认回鼠标（`reader/stray_mouse.rs`），终端的回话截下（`reader/replies.rs`），
/// 一批里一口气来的一串按键认是不是粘贴（`reader/burst.rs`）。认完当场交出去，不设定时器等下一个（2026-12-02 主人：「无论如何
/// 都不应该等」；原来每个写字的键先攒 8 毫秒看有没有下一个，lite2 的基准测试量出打一个字 9～14 毫秒才显示，`Esc`、`[` 还多等
/// 20 毫秒）。一串被拆在两次读里的（`ESC` 正好落在上一次读的末尾）认不出来，照原样交回。
async fn read_until_knocked(send: &impl Fn(Read) -> bool, knock: &Notify) -> bool {
    let mut events = EventStream::new();
    let mut strays = StrayMouse::default();
    let mut replies = Replies::default();
    let mut burst = Burst::default();
    let hand = |out: Vec<Read>| out.into_iter().all(send);
    loop {
        tokio::select! {
            got = poll_fn(|cx| std::pin::Pin::new(&mut events).poll_next(cx)) => match got {
                Some(Ok(event)) => {
                    let (batch, alive) = ready_too(&mut events, event).await;
                    if !hand(judge(&mut strays, &mut replies, &mut burst, batch)) || !alive {
                        return false;
                    }
                }
                // 上一份事件流扔掉时的叫醒没人收，留到了这一份：不是终端出错，接着等。
                Some(Err(e)) if e.kind() == ErrorKind::Interrupted => {}
                _ => return false,
            },
            () = knock.notified() => return true,
        }
    }
}

/// 读到 `first` 以后，同一次读进来、已经在 crossterm 手里的接着拿：`poll(0)` 只问不等；刚交出一个事件时 crossterm 叫醒用的
/// 那条线程闲着、不占着读的锁，问得准，再拿一个当场就有，不会把叫醒的那一路换成别的。Windows 上问一句答「没有」的不一定真没有，
/// 照 `reader/queued.rs` 问到底。交回这一批和终端还读不读得了。
async fn ready_too(events: &mut EventStream, first: Event) -> (Vec<Event>, bool) {
    let mut batch = vec![first];
    while queued::more() {
        match poll_fn(|cx| std::pin::Pin::new(&mut *events).poll_next(cx)).await {
            Some(Ok(event)) => batch.push(event),
            Some(Err(e)) if e.kind() == ErrorKind::Interrupted => break,
            _ => return (batch, false),
        }
    }
    (batch, true)
}

/// 一批认完交回：鼠标上报、回话、粘贴各认一遍，这一批里没凑成整串的照原样放回（不留到下一批）。
fn judge(
    strays: &mut StrayMouse,
    replies: &mut Replies,
    burst: &mut Burst,
    batch: Vec<Event>,
) -> Vec<Read> {
    let mut events: Vec<Event> = batch
        .into_iter()
        .flat_map(|event| strays.feed(backspace_from_ctrl_h(event)))
        .collect();
    events.extend(strays.expire());
    let mut reads: Vec<Read> = events
        .into_iter()
        .flat_map(|event| replies.feed(event))
        .collect();
    reads.extend(replies.expire());
    burst.batch(reads)
}

/// 有的终端把退格键发成 `Ctrl+H`（0x08），crossterm 读成 `Ctrl` 加 `h`，原来哪都不认、删不了字（2026-11-25 查出）：
/// 当成退格（readline 的老规矩），输入框、shell 里答话、配置页的框照退格办，碰到块整块删。开了 kitty 键盘协议的终端
/// 退格另有一码，有意按 `Ctrl+H` 的也是退格。
fn backspace_from_ctrl_h(event: Event) -> Event {
    match event {
        Event::Key(key)
            if key.code == KeyCode::Char('h') && key.modifiers == KeyModifiers::CONTROL =>
        {
            Event::Key(KeyEvent {
                code: KeyCode::Backspace,
                modifiers: KeyModifiers::NONE,
                ..key
            })
        }
        other => other,
    }
}
