//! 在后台问文件系统（2026-11-28 审计第一批第 7 条；项目主人定过「电脑卡了打开 agent 来修，它不能跟着卡」）：画帧时要知道
//! 模型给的路径在不在（步骤标题、回答里的路径能不能点）、展示的文件改没改、有几行。原来在主线程上当场 `stat`、读文件，路径
//! 在挂死的网络盘（断了线的 sshfs、硬挂载的 NFS）上时主线程停在系统调用里，界面卡死，`Ctrl+C` 也按不动。
//!
//! 现在界面线程只读这里记着的答案：没问过的、答案旧了（过了 [`FRESH`]，或者一件工具有了结果以后，[`refresh`]）的排到后台
//! 线程去问，这一帧先照「不知道」画（不画成能点的路径）；问回来答案变了才叫醒主循环重画（不轮询、不定时醒，蓝图「空闲
//! 不醒」）。挂死的那一个问题一直在问，同一个问题不再排第二遍；同时在问的最多 [`MOST_FLYING`] 个，挂死的占满了，别的先照
//! 记着的画。
//!
//! 只有装了叫醒（[`run_in_background`]，终端界面的主循环启动时装）的线程这样做；没有主循环可叫醒的（shellhook 印一轮就走）
//! 照旧当场问。记着的答案照线程分开：界面只在主线程上画。

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant, SystemTime};

/// 叫醒主循环。
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// 答案记着多久算新的：过了再画到它的时候，后台再问一遍（文件后来没了、改了，卡片跟着换）。
const FRESH: Duration = Duration::from_secs(2);

/// 同时最多在问几个：挂死的问题占着线程不还，满了别的先不问。
const MOST_FLYING: usize = 8;

/// 最多记几个问题的答案：多了清掉不在问的那些（之后要用的再问一遍）。
const MOST_KEPT: usize = 4096;

/// 问文件系统的一件事。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Question {
    /// 这个路径在不在（文件、目录都算）。
    Exists(PathBuf),
    /// 这个路径的大小、修改时间。
    Meta(PathBuf),
    /// 这个文件有几行（整个读进来数）。
    Lines(PathBuf),
}

/// 问回来的。
#[derive(Debug, Clone, PartialEq, Eq)]
enum Answer {
    Exists(bool),
    Meta(Option<Meta>),
    Lines(Option<usize>),
}

/// 一个路径的样子：读不到的是 `None`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Meta {
    /// 是普通文件。
    pub is_file: bool,
    /// 多少字节。
    pub len: u64,
    /// 修改时间；文件系统给不出的是 `None`。
    pub modified: Option<SystemTime>,
}

impl Meta {
    /// 当场问：取 `path` 的大小、修改时间，读不到的是 `None`。会卡在挂死的盘上，界面线程别直接调。
    pub fn read(path: &Path) -> Option<Meta> {
        #[cfg(test)]
        test_support::count_fs();
        let meta = std::fs::metadata(path).ok()?;
        Some(Meta {
            is_file: meta.is_file(),
            len: meta.len(),
            modified: meta.modified().ok(),
        })
    }
}

impl Question {
    /// 当场问一遍。
    fn look(&self) -> Answer {
        match self {
            Question::Exists(path) => {
                #[cfg(test)]
                test_support::count_fs();
                Answer::Exists(path.exists())
            }
            Question::Meta(path) => Answer::Meta(Meta::read(path)),
            Question::Lines(path) => Answer::Lines(count_lines(path)),
        }
    }
}

/// 整个读进来数几行：最后一行没有换行的也算一行。
fn count_lines(path: &Path) -> Option<usize> {
    #[cfg(test)]
    test_support::count_fs();
    let text = std::fs::read(path).ok()?;
    let n = text.iter().filter(|&&b| b == b'\n').count();
    Some(if text.last().is_some_and(|&b| b != b'\n') {
        n + 1
    } else {
        n
    })
}

/// 记着的一个答案。
struct Kept {
    /// 问回来的；还没回来的是 `None`。
    answer: Option<Answer>,
    /// 什么时候问回来的。
    at: Option<Instant>,
    /// 正在后台问。
    flying: bool,
}

/// 一个线程上记着的答案、在问的几个、回来的路。
struct Book {
    kept: HashMap<Question, Kept>,
    flying: usize,
    /// 同时在问的最多几个（平常是 [`MOST_FLYING`]；测试可以调小，`test_support::cap_flying`）。
    most_flying: usize,
    wake: Wake,
    back: Sender<(Question, Answer)>,
    returned: Receiver<(Question, Answer)>,
}

thread_local! {
    /// 这个线程装了叫醒才有：答案在后台问。
    static BOOK: RefCell<Option<Book>> = const { RefCell::new(None) };
    /// 画的时候问过几次（排一条前后各看一眼，变了就是这一条用到了答案，答案变了要重排它，`row_cache`）。
    static ASKED: Cell<u64> = const { Cell::new(0) };
    /// 答案变过几次。
    static REVISION: Cell<u64> = const { Cell::new(0) };
}

/// 这个线程以后在后台问文件系统，问回来答案变了照 `wake` 叫醒（终端界面的主循环启动时装）。
pub fn run_in_background(wake: Wake) {
    let (back, returned) = channel();
    BOOK.with_borrow_mut(|book| {
        *book = Some(Book {
            kept: HashMap::new(),
            flying: 0,
            most_flying: MOST_FLYING,
            wake,
            back,
            returned,
        });
    });
}

/// 画的时候问过几次。
pub fn asked() -> u64 {
    ASKED.with(Cell::get)
}

/// 画的时候用了照答案排好、记着的东西（`md_cache`）：也算问过，答案变了照样重排。
pub fn used() {
    ASKED.with(|n| n.set(n.get() + 1));
}

/// 答案变过几次（先收下后台问回来的）。
pub fn revision() -> u64 {
    BOOK.with_borrow_mut(|book| {
        if let Some(book) = book.as_mut() {
            book.collect();
        }
    });
    REVISION.with(Cell::get)
}

/// 文件可能变了（一件工具有了结果、人自己跑的命令跑完了）：记着的答案都算旧的，照旧先画着，再画到时在后台重问，变了的叫醒
/// 重画。原来每帧当场问，改了的文件下一帧就跟着变；记着答案以后要有个时候重问，又不能定时去看（「空闲不醒」）。
pub fn refresh() {
    BOOK.with_borrow_mut(|book| {
        if let Some(book) = book.as_mut() {
            for kept in book.kept.values_mut() {
                kept.at = None;
            }
        }
    });
}

/// 这个路径在不在：还不知道的是 `None`。
pub fn exists(path: &Path) -> Option<bool> {
    match ask(Question::Exists(path.to_path_buf()))? {
        Answer::Exists(yes) => Some(yes),
        Answer::Meta(_) | Answer::Lines(_) => None,
    }
}

/// 这个路径的大小、修改时间（读不到的是里面那个 `None`）：还不知道的是 `None`。
pub fn meta(path: &Path) -> Option<Option<Meta>> {
    match ask(Question::Meta(path.to_path_buf()))? {
        Answer::Meta(meta) => Some(meta),
        Answer::Exists(_) | Answer::Lines(_) => None,
    }
}

/// 这个文件有几行（读不了的是里面那个 `None`）：还不知道的是 `None`。
pub fn lines(path: &Path) -> Option<Option<usize>> {
    match ask(Question::Lines(path.to_path_buf()))? {
        Answer::Lines(n) => Some(n),
        Answer::Exists(_) | Answer::Meta(_) => None,
    }
}

/// 问一件事：没装叫醒的当场问；装了的交记着的答案，没有、旧了的排到后台问。
fn ask(question: Question) -> Option<Answer> {
    used();
    BOOK.with_borrow_mut(|book| match book.as_mut() {
        None => Some(question.look()),
        Some(book) => book.ask(question),
    })
}

impl Book {
    /// 收下后台问回来的：答案变了的记一次变动。
    fn collect(&mut self) {
        while let Ok((question, answer)) = self.returned.try_recv() {
            let kept = self.kept.entry(question).or_insert(Kept {
                answer: None,
                at: None,
                flying: true,
            });
            if kept.flying {
                kept.flying = false;
                self.flying = self.flying.saturating_sub(1);
            }
            if kept.answer.as_ref() != Some(&answer) {
                REVISION.with(|n| n.set(n.get() + 1));
            }
            kept.answer = Some(answer);
            kept.at = Some(Instant::now());
        }
    }

    fn ask(&mut self, question: Question) -> Option<Answer> {
        self.collect();
        if self.kept.len() >= MOST_KEPT && !self.kept.contains_key(&question) {
            self.kept.retain(|_, k| k.flying);
        }
        let can_fly = self.flying < self.most_flying;
        let kept = self.kept.entry(question.clone()).or_insert(Kept {
            answer: None,
            at: None,
            flying: false,
        });
        let stale = kept.at.is_none_or(|at| at.elapsed() >= FRESH);
        if stale && !kept.flying && can_fly {
            let before = kept.answer.clone();
            let back = self.back.clone();
            let wake = self.wake.clone();
            let spawned = std::thread::Builder::new()
                .name("miyu-tui-probe".into())
                .spawn(move || {
                    let answer = question.look();
                    let changed = before.as_ref() != Some(&answer);
                    // 界面关了、这个线程上不再收的，问回来的不要了。
                    if back.send((question, answer)).is_ok() && changed {
                        wake();
                    }
                });
            if spawned.is_ok() {
                kept.flying = true;
                self.flying += 1;
            }
        }
        kept.answer.clone()
    }
}

#[cfg(test)]
mod test_support;
#[cfg(test)]
pub use test_support::*;
#[cfg(test)]
mod tests;
