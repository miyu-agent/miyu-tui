//! 在后台打开一个文件、在文件夹里选中它（蓝图 `tui.md`「文件修改」第 2a 条）：看文件在不在、问默认程序、等文件管理器答话都不在
//! 界面的线程上做（路径在挂死的网络盘上时会一直停在那）。做完照 `wake` 叫醒主循环，要说一句的由界面说。

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use super::{Env, Launched, launch, reveal, runs};
use crate::notify::Wake;

/// 做什么。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    /// 用系统给这种文件定的默认程序打开。
    Open,
    /// 打开所在的文件夹，选中它。
    Reveal,
}

/// 做成了什么。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// 照要的做了。
    Done,
    /// 打开就会运行的文件：没开，改成在文件夹里选中了。
    Selected,
    /// 文件不在了，或者是管道、设备这些。
    Missing,
    /// 没有能用的程序。
    Nothing,
}

/// 当场做（要等，在后台线程里叫）：`path` 是绝对路径。
pub fn act(what: What, path: &Path, env: &Env) -> Outcome {
    if !path.is_file() && !path.is_dir() {
        return Outcome::Missing;
    }
    let runs = what == What::Open && runs::runs(path);
    let (done, outcome) = match what {
        What::Open if !runs => (
            launch(path, "application/octet-stream", env) != Launched::Nothing,
            Outcome::Done,
        ),
        What::Open => (reveal::reveal(path, env), Outcome::Selected),
        What::Reveal => (reveal::reveal(path, env), Outcome::Done),
    };
    if done { outcome } else { Outcome::Nothing }
}

/// 要做的、做完的。
pub struct Opener {
    /// 照哪里找程序：生产照这个进程的，测试换成假的。
    pub env: Env,
    tx: Sender<(PathBuf, Outcome)>,
    rx: Receiver<(PathBuf, Outcome)>,
    /// 做完叫醒主循环（`main.rs` 装上）。
    wake: Option<Wake>,
    /// 上一回要的是什么、什么时候：双击、按住不放只算一回。
    last: Option<(What, PathBuf, Instant)>,
}

impl Default for Opener {
    fn default() -> Self {
        let (tx, rx) = channel();
        Self {
            env: Env::current(),
            tx,
            rx,
            wake: None,
            last: None,
        }
    }
}

impl Opener {
    /// 做完怎么叫醒主循环。
    pub fn set_wake(&mut self, wake: Wake) {
        self.wake = Some(wake);
    }

    /// 在后台对 `path` 做 `what`；离上一回同样的不到 `gap` 的不做。
    pub fn ask(&mut self, what: What, path: PathBuf, gap: Duration) {
        let now = Instant::now();
        let again = self
            .last
            .as_ref()
            .is_some_and(|(w, p, at)| (*w, p) == (what, &path) && now.duration_since(*at) < gap);
        self.last = Some((what, path.clone(), now));
        if again {
            return;
        }
        let (env, tx, wake) = (self.env.clone(), self.tx.clone(), self.wake.clone());
        std::thread::spawn(move || {
            let outcome = act(what, &path, &env);
            // 界面已经关了的，做完也没人收。
            if tx.send((path, outcome)).is_ok()
                && let Some(wake) = wake
            {
                wake();
            }
        });
    }

    /// 上一回要的是什么。
    #[cfg(test)]
    pub fn asked(&self) -> Option<(What, &Path)> {
        self.last.as_ref().map(|(w, p, _)| (*w, p.as_path()))
    }

    /// 收下做完的一件：哪个文件、做成了什么。
    pub fn take(&mut self) -> Option<(PathBuf, Outcome)> {
        self.rx.try_recv().ok()
    }
}
