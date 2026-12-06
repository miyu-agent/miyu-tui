//! 读系统剪贴板里的字（`Ctrl+V`，蓝图 `tui.md`「按键」）：macOS、Windows 在进程里直接问系统（`system.rs`）；Linux 按顺序
//! 试剪贴板命令，第一个读得到的算数，每个最多等一会儿（卡住的剪贴板命令不能把界面也卡住）。图、复制的文件在 `image.rs`。
//!
//! 经 SSH 连过来时读的是那台机器的剪贴板；要粘手边的东西，用终端自己的粘贴（走括号粘贴，不经这里）。

use std::io::Read;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

/// 一个剪贴板命令最多等多久。
pub(super) fn wait() -> Duration {
    Duration::from_secs(1)
}

/// 读不到：这台机器上没有能用的剪贴板命令，或者都失败了、卡住了，或者读出来的不是字。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unreadable;

/// 读字没读成（[`read_raw`]）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Raw {
    /// 每个剪贴板命令都读不到（没装、失败、卡住）。
    Unreadable,
    /// 读出来的不是字（不是 UTF-8）：多半是图的原始字节（剪贴板没说清有哪几种时，`wl-paste` 交出的就是这个）。
    Bytes(Vec<u8>),
}

/// 读系统剪贴板里的字。剪贴板是空的交回空字符串。
///
/// # Errors
///
/// 读不到、读出来的不是字时交回 [`Unreadable`]。
pub fn read() -> Result<String, Unreadable> {
    read_raw().map_err(|_| Unreadable)
}

/// 同 [`read`]，读出来的不是字的交回那些字节（shellhook 拿来认一次是不是图：认不出也不能当字插进命令行）。
///
/// # Errors
///
/// 见 [`Raw`]。
pub fn read_raw() -> Result<String, Raw> {
    if let Some(text) = super::system::text() {
        return text.ok_or(Raw::Unreadable);
    }
    let list = candidates(this_os(), wayland());
    let allowed: Vec<_> = list
        .into_iter()
        .filter(|(cmd, _)| super::allowed(cmd))
        .collect();
    read_with(&allowed, wait())
}

/// 这台机器上读剪贴板依次试的命令名（shellhook 的 `doctor` 照它查在不在）。
pub fn tools() -> Vec<&'static str> {
    candidates(this_os(), wayland())
        .into_iter()
        .map(|(tool, _)| tool)
        .collect()
}

pub(super) fn this_os() -> Os {
    if cfg!(target_os = "macos") {
        Os::Mac
    } else if cfg!(windows) {
        Os::Windows
    } else {
        Os::Linux
    }
}

pub(super) fn wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some()
}

/// 哪种系统。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Os {
    Linux,
    Mac,
    Windows,
}

/// 这种系统上依次试哪些命令（命令、参数）。Linux 有 Wayland 的先试 `wl-paste`。macOS 平常在进程里问（`system.rs`），
/// `pbpaste` 是问不了时（测具起的界面里）的退路；Windows 只在进程里问，不起程序（2026-12-02 主人报 `Alt+V` 贴图慢：原来每次
/// 起一个 PowerShell，冷启动一秒多）。
pub(super) fn candidates(os: Os, wayland: bool) -> Vec<(&'static str, &'static [&'static str])> {
    match os {
        Os::Mac => vec![("pbpaste", &[])],
        Os::Windows => Vec::new(),
        Os::Linux => {
            let mut list: Vec<(&str, &[&str])> = Vec::new();
            if wayland {
                list.push(("wl-paste", &["--no-newline"]));
            }
            list.push(("xclip", &["-selection", "clipboard", "-o"]));
            list.push(("xsel", &["--clipboard", "--output"]));
            list
        }
    }
}

/// 依次试 `list` 里的命令，第一个读出字的算数；每个最多等 `wait`。读出来不是 UTF-8 的（剪贴板里是图片：`wl-paste` 交出
/// PNG 的原始字节）当没读到、接着试下一个，不硬转成一串替代符（2026-10-22 项目主人在确认的理由里 `Ctrl+V`，贴进来一大片
/// 乱码）；都没读出字的，有读出字节的交回头一份字节。
pub(super) fn read_with(list: &[(&str, &[&str])], wait: Duration) -> Result<String, Raw> {
    let mut bytes = None;
    for (cmd, args) in list {
        let Some(out) = run_bytes(cmd, args, wait) else {
            continue;
        };
        match String::from_utf8(out) {
            Ok(text) => return Ok(text),
            Err(not_text) => {
                bytes.get_or_insert_with(|| not_text.into_bytes());
            }
        }
    }
    Err(bytes.map_or(Raw::Unreadable, Raw::Bytes))
}

/// 跑一个命令，读它的输出；没装、失败、到点还没完的交回 `None`（到点的杀掉）。输出边跑边在另一个线程里读：
/// 剪贴板里东西多时（超过管道的缓冲），命令要等人读走才写得完、才会退出。读输出也只等到点：命令起的子进程还拿着管道的，
/// 读不到头（审计 #077：原来到点杀了命令还一直等读完，`Ctrl+V` 把界面卡死），读的线程留给它，管道关了自己收工。
pub(super) fn run_bytes(cmd: &str, args: &[&str], wait: Duration) -> Option<Vec<u8>> {
    let mut child = Command::new(cmd)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    let (sender, read) = std::sync::mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let mut out = Vec::new();
        // 没人等了（到点放弃了）发不出去，不要紧
        drop(sender.send(stdout.read_to_end(&mut out).map(|_| out)));
    });
    let start = Instant::now();
    let status = finish(&mut child, wait);
    // 命令退出了、输出也该读完了；到点前读不到头的（子进程拿着管道）也当读不到。留一点读最后一截的余量。
    let left = wait
        .saturating_sub(start.elapsed())
        .max(Duration::from_millis(100));
    status.filter(std::process::ExitStatus::success)?;
    read.recv_timeout(left).ok()?.ok()
}

/// 等命令退出，最多等 `wait`；到点还没退出的杀掉，交回 `None`。
pub(super) fn finish(child: &mut Child, wait: Duration) -> Option<ExitStatus> {
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status),
            Ok(None) if start.elapsed() < wait => std::thread::sleep(Duration::from_millis(5)),
            _ => {
                // 杀不掉、等不到也没别的办法：到点就当读不到。
                child.kill().unwrap_or_default();
                child.wait().map(drop).unwrap_or_default();
                return None;
            }
        }
    }
}

#[cfg(test)]
mod tests;
