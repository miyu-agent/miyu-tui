//! 复制（蓝图 `tui.md`「鼠标复制」、`/copy`、导出）：先写系统剪贴板，系统剪贴板用不了的才发 OSC 52 让终端替我们写。
//!
//! 2026-12-02 主人在 Mac 上报：终端界面里选中的字没进剪贴板，粘出来还是旧的。原来只发 OSC 52，macOS 自带的「终端」不认它，
//! GNOME 终端这类也不认。主人定的规矩：不靠哪一个终端的私有功能，各平台用系统剪贴板兜底——macOS 在进程里写
//! `NSPasteboard`（问不了时 `pbcopy`），Windows 在进程里写系统剪贴板，Linux 有 Wayland 的用 `wl-copy`、有 X11 的用
//! `xclip`、`xsel`。经 SSH 连过来的（那台机器的剪贴板不是人手边的）、没有图形界面的、上面都失败的，才发 OSC 52：它不依赖
//! 平台的剪贴板，经 SSH 也能用，终端不认时静悄悄地没效果。

use std::io::{self, Write};
use std::process::{Command, Stdio};

use super::read::{Os, finish, this_os, wait, wayland};

/// 写系统剪贴板的一种办法。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Writer {
    /// 进程里直接写（macOS、Windows，`system.rs`）。
    Native,
    /// 起一个命令，字从标准输入给它（命令、参数）。
    Command(&'static str, &'static [&'static str]),
}

/// 这一回在哪：用来挑写剪贴板的办法。
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Place {
    /// 经 SSH 连过来的。
    pub ssh: bool,
    /// 有 Wayland。
    pub wayland: bool,
    /// 有 X11。
    pub x11: bool,
    /// 能在进程里直接写（`system::native`）。
    pub native: bool,
}

impl Place {
    fn here() -> Self {
        let set = |name: &str| std::env::var_os(name).is_some_and(|v| !v.is_empty());
        Self {
            ssh: set("SSH_CONNECTION") || set("SSH_TTY") || set("SSH_CLIENT"),
            wayland: wayland(),
            x11: set("DISPLAY"),
            native: super::system::native(),
        }
    }
}

/// 照先后试的办法；一个都没有的只能发 OSC 52。
pub(super) fn writers(os: Os, place: Place) -> Vec<Writer> {
    if place.ssh {
        return Vec::new();
    }
    let mut list = Vec::new();
    match os {
        Os::Mac => {
            if place.native {
                list.push(Writer::Native);
            }
            list.push(Writer::Command("pbcopy", &[]));
        }
        Os::Windows => {
            if place.native {
                list.push(Writer::Native);
            }
        }
        Os::Linux => {
            if place.wayland {
                list.push(Writer::Command("wl-copy", &[]));
            }
            if place.x11 {
                list.push(Writer::Command("xclip", &["-selection", "clipboard", "-i"]));
                list.push(Writer::Command("xsel", &["--clipboard", "--input"]));
            }
        }
    }
    list
}

/// 真去写（测试里换成假的）。
pub(super) trait Run {
    /// 用这一种办法写；写成了是 `true`。
    fn write(&self, writer: Writer, text: &str) -> bool;
}

/// 真的写。
struct System;

impl Run for System {
    fn write(&self, writer: Writer, text: &str) -> bool {
        match writer {
            Writer::Native => super::system::write(text),
            Writer::Command(cmd, args) => super::allowed(cmd) && feed(cmd, args, text),
        }
    }
}

/// 把 `text` 放进剪贴板：系统剪贴板写成了就不发 OSC 52，都没成的发。
///
/// # Errors
///
/// 要发 OSC 52、写终端失败时返回错误。
pub fn copy(text: &str) -> io::Result<()> {
    copy_with(
        text,
        &writers(this_os(), Place::here()),
        &System,
        &mut io::stdout().lock(),
    )
}

/// 同 [`copy`]：依次试 `list`，都没成的往 `out` 写 OSC 52。
pub(super) fn copy_with(
    text: &str,
    list: &[Writer],
    run: &dyn Run,
    out: &mut dyn Write,
) -> io::Result<()> {
    if list.iter().any(|&writer| run.write(writer, text)) {
        return Ok(());
    }
    write!(out, "\x1b]52;c;{}\x07", base64(text.as_bytes()))?;
    out.flush()
}

/// 起命令，字从标准输入给它，等它退出（最多等一会儿，卡住的放弃）；成功退出的是 `true`。`wl-copy`、`xclip`、`xsel` 收完字
/// 自己分出一个后台进程守着剪贴板，前台的马上退出；标准输出、错误接空，后台那个不拿着这边的管道。
pub(super) fn feed(cmd: &str, args: &[&str], text: &str) -> bool {
    let Ok(mut child) = Command::new(cmd)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    // 字多的另起一个线程写：命令不读、管道满了时这边不卡住，到点杀掉它，写的线程跟着出错收工。
    if let Some(mut stdin) = child.stdin.take() {
        let bytes = text.as_bytes().to_vec();
        std::thread::spawn(move || {
            // 写不进去（命令先退出了）照命令的退出码算
            stdin.write_all(&bytes).unwrap_or_default();
        });
    }
    finish(&mut child, wait()).is_some_and(|status| status.success())
}

/// 标准的 base64，带补齐。
fn base64(bytes: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

#[cfg(test)]
mod tests;
