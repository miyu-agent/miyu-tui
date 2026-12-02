//! 在进程里直接问系统剪贴板（macOS 的 `NSPasteboard`，`mac_board.rs`；Windows 的剪贴板接口，`windows.rs`）：不起程序。
//! Linux 没有这一层，照旧起 `wl-paste`、`xclip` 这些命令。
//!
//! 单元测试里、测具起的界面里（设了 `MIYU_TUI_FAKES`）不在进程里问：不碰跑测试那台机器上的剪贴板。这时 macOS 照命令那条路
//! （测具放了假的 `pbcopy`、`pbpaste`），Windows 当读不到、写不成（写的照 OSC 52）。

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

/// 图：交回 `Some`（里面是字节和扩展名，没有图的是 `None`），问不了的 `None`。
pub(super) fn image() -> Option<Option<(Vec<u8>, &'static str)>> {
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

    pub(super) fn files() -> Option<String> {
        apple::files(&General)
    }

    /// 只有 TIFF 的照原来的办法起一次 `osascript` 要 PNG（`image.rs`）。
    pub(super) fn image() -> Option<(Vec<u8>, &'static str)> {
        match apple::image(&General) {
            Picture::Got(bytes, ext) => Some((bytes, ext)),
            Picture::Tiff => super::super::image::tiff_as_png().map(|png| (png, "png")),
            Picture::Nothing => None,
        }
    }
}

#[cfg(windows)]
mod here {
    pub(super) use super::super::windows::{files, text, write};

    pub(super) fn image() -> Option<(Vec<u8>, &'static str)> {
        super::super::windows::image().map(|png| (png, "png"))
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

    pub(super) fn image() -> Option<(Vec<u8>, &'static str)> {
        None
    }

    pub(super) fn write(_: &str) -> bool {
        false
    }
}
