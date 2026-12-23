//! 用程序开一个本机的文件（蓝图 `tui.md`「展示」第 7 条，2026-10-17 项目主人照推荐定）：先交系统给这种文件定的默认
//! 程序；没有的交浏览器；浏览器也没有的交回 [`Launched::Nothing`]，由界面写「没有能打开它的程序」和副本的路径。
//! 不等打开它的程序、不管它的输出。

use std::path::Path;
use std::process::{Command, Stdio};

/// 交给谁开了。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Launched {
    /// 系统的默认程序。
    Default,
    /// 浏览器。
    Browser,
    /// 没有能打开它的程序。
    Nothing,
}

/// Linux 上没设 `$BROWSER` 时挨个试的浏览器。
#[cfg(all(unix, not(target_os = "macos")))]
const BROWSERS: [&str; 7] = [
    "firefox",
    "chromium",
    "chromium-browser",
    "google-chrome",
    "google-chrome-stable",
    "brave-browser",
    "microsoft-edge",
];

/// 找程序的地方：生产照这个进程的 `PATH`、`$BROWSER`，测试换成假的。
#[derive(Debug, Clone, Default)]
pub struct Env {
    /// 找程序的 `PATH`；`None` 照这个进程的。
    pub path: Option<std::ffi::OsString>,
    /// `$BROWSER`；`None` 是没设。
    pub browser: Option<String>,
    /// 找桌面文件的几个目录（各自下面的 `applications/`）；`None` 照 `XDG_DATA_HOME`、`XDG_DATA_DIRS`。只有 Linux 用。
    #[cfg_attr(not(all(unix, not(target_os = "macos"))), allow(dead_code))]
    pub data_dirs: Option<Vec<std::path::PathBuf>>,
}

impl Env {
    /// 这个进程的。单元测试里一个程序都找不到：跑测试不真的打开东西，要看收到什么的自己给一套假的。
    pub fn current() -> Env {
        if cfg!(test) {
            return Env {
                path: Some("/nonexistent-miyu-test".into()),
                ..Env::default()
            };
        }
        Env {
            path: None,
            browser: std::env::var("BROWSER").ok(),
            data_dirs: None,
        }
    }

    /// 一条命令：照这里的 `PATH` 找程序，在自己的进程组里跑。和界面同一组的，关掉终端窗口时一起收到挂断信号，打开的程序（连它
    /// 再起的）跟着没了（「展示」第 7 条，OF-9）。Windows 不用换：关窗口只关连着这个控制台的，`rundll32`、`explorer`、浏览器是
    /// 图形程序，不连；`CREATE_NEW_PROCESS_GROUP` 只管 `Ctrl+C`。
    fn command(&self, program: &str) -> Command {
        let mut command = Command::new(program);
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        if let Some(path) = &self.path {
            command.env("PATH", path);
        }
        command
    }
}

/// 开 `path`（`media_type` 是核心认的种类）。
pub fn launch(path: &Path, media_type: &str, env: &Env) -> Launched {
    if default_program(path, media_type, env) {
        return Launched::Default;
    }
    if browser(path, env) {
        return Launched::Browser;
    }
    Launched::Nothing
}

/// 起一个程序，不等它（另起一个线程收尸）；起不来是 `false`。Windows 的单元测试里一律不起：那里先找系统目录再找 `PATH`，
/// 假的 `PATH` 拦不住。
fn spawn(mut command: Command) -> bool {
    if cfg!(all(windows, test)) {
        return false;
    }
    let child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    match child {
        Ok(mut child) => {
            std::thread::spawn(move || child.wait().is_ok());
            true
        }
        Err(_) => false,
    }
}

/// 跑一个程序、等它退出：退出码是不是 0；起不来的是 `None`。要等，在后台线程里叫。
#[cfg(unix)]
fn finished(mut command: Command) -> Option<bool> {
    let status = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    status.ok().map(|s| s.success())
}

/// `$BROWSER` 里写的：冒号隔开的几个，第一个起得来的算；带 `%s` 的把它换成路径。
fn from_env(path: &Path, env: &Env) -> bool {
    let Some(list) = &env.browser else {
        return false;
    };
    let target = path.display().to_string();
    list.split(':')
        .filter(|s| !s.trim().is_empty())
        .any(|entry| {
            let mut words = entry.split_whitespace();
            let Some(program) = words.next() else {
                return false;
            };
            let mut command = env.command(program);
            let mut placed = false;
            for word in words {
                if word.contains("%s") {
                    command.arg(word.replace("%s", &target));
                    placed = true;
                } else {
                    command.arg(word);
                }
            }
            if !placed {
                command.arg(&target);
            }
            spawn(command)
        })
}

pub mod opener;
mod reveal;
mod runs;

#[cfg(all(unix, not(target_os = "macos")))]
mod linux;
#[cfg(all(unix, not(target_os = "macos")))]
use linux::default_program;

#[cfg(all(unix, not(target_os = "macos")))]
fn browser(path: &Path, env: &Env) -> bool {
    from_env(path, env)
        || BROWSERS.iter().any(|name| {
            let mut command = env.command(name);
            command.arg(path);
            spawn(command)
        })
}

#[cfg(target_os = "macos")]
fn default_program(path: &Path, _media_type: &str, env: &Env) -> bool {
    // `open` 找不到能开它的程序时退出码不是 0：等它（一般不到十分之一秒）。
    env.command("open")
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

#[cfg(target_os = "macos")]
fn browser(path: &Path, env: &Env) -> bool {
    from_env(path, env)
        || env
            .command("open")
            .args(["-a", "Safari"])
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
}

#[cfg(windows)]
fn default_program(path: &Path, _media_type: &str, env: &Env) -> bool {
    // 交给系统的处理程序（同 `open.rs`）：分不出有没有默认程序，交出去就算开了。
    let mut command = env.command("rundll32.exe");
    command.arg("url.dll,FileProtocolHandler").arg(path);
    spawn(command)
}

#[cfg(windows)]
fn browser(path: &Path, env: &Env) -> bool {
    from_env(path, env)
}

#[cfg(test)]
mod tests;
