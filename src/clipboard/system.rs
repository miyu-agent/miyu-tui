//! 在进程里直接问系统剪贴板（macOS 的 `NSPasteboard`，`mac_board.rs`；Windows 的剪贴板接口，`windows.rs`）：不起程序。
//! Linux 没有这一层，照旧起 `wl-paste`、`xclip` 这些命令。
//!
//! 单元测试里、测具起的界面里（设了 `MIYU_TUI_FAKES`）不在进程里问：不碰跑测试那台机器上的剪贴板。这时 macOS 照命令那条路
//! （测具放了假的 `pbcopy`、`pbpaste`），Windows 当读不到、写不成（写的照 OSC 52）。

use super::image::Found;

/// 能在进程里直接问：macOS、Windows，不在测试里。
pub(super) fn native() -> bool {
    (cfg!(target_os = "macos") || cfg!(windows))
        && !cfg!(test)
        && std::env::var_os("MIYU_TUI_FAKES").is_none()
}

/// 进程里问的那一套叫什么（shellhook 的 `doctor` 写）；没有的是 `None`。
pub fn native_name() -> Option<&'static str> {
    if !native() {
        return None;
    }
    Some(if cfg!(windows) {
        "Windows clipboard"
    } else {
        "NSPasteboard"
    })
}

/// 读字：进程里问得了的交回 `Some`（里面是 `None` 的是没有字），问不了的 `None`（照命令那条路）。
pub(super) fn text() -> Option<Option<String>> {
    native().then(here::text)
}

/// 复制的文件：交回 `Some`（里面是路径一行一个，没有的是 `None`），问不了的 `None`。
pub(super) fn files() -> Option<Option<String>> {
    native().then(here::files)
}

/// 图：交回 `Some`（里面是取到了什么），问不了的 `None`。
pub(super) fn image() -> Option<Found> {
    native().then(here::image)
}

/// 写字；写成了是 `true`，问不了的、没写成的是 `false`。
pub(super) fn write(text: &str) -> bool {
    native() && here::write(text)
}

#[cfg(target_os = "macos")]
mod here {
    pub(super) use super::super::mac_board::{text, write};

    use super::super::apple::{self, Picture};
    use super::super::mac_board::General;
    use super::Found;

    pub(super) fn files() -> Option<String> {
        apple::files(&General)
    }

    /// TIFF 进程里换不成 PNG 的照原来的办法起一次 `osascript` 要 PNG（`image.rs`）。
    pub(super) fn image() -> Found {
        match apple::image(&General) {
            Picture::Got(bytes, ext) => Found::Got(bytes, ext),
            Picture::Tiff => super::super::image::tiff_as_png()
                .map_or(Found::Failed, |png| Found::Got(png, "png")),
            Picture::Failed => Found::Failed,
            Picture::Nothing => Found::Absent,
        }
    }
}

#[cfg(windows)]
mod here {
    pub(super) use super::super::windows::{files, text, write};

    use super::Found;

    pub(super) fn image() -> Found {
        super::super::windows::image().map_or(Found::Absent, |png| Found::Got(png, "png"))
    }
}

/// 别的系统没有进程里问的这一层（[`native`] 一定是 `false`，走不到这里）。
#[cfg(not(any(target_os = "macos", windows)))]
mod here {
    pub(super) fn text() -> Option<String> {
        None
    }

    pub(super) fn files() -> Option<String> {
        None
    }

    pub(super) fn image() -> super::Found {
        super::Found::Absent
    }

    pub(super) fn write(_: &str) -> bool {
        false
    }
}
