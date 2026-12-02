//! Windows 上在进程里直接读写系统剪贴板（只在 Windows 上编，`clipboard-win` 的安全接口）：字（`CF_UNICODETEXT`）、复制的
//! 文件（`CF_HDROP`）、图（浏览器、截图工具注册的 `PNG` 直接用；只有位图的读成 BMP、换成 PNG，`bitmap.rs`），写字也一样。
//!
//! 2026-12-02 主人在 Windows 虚拟机里报 `Alt+V` 贴图有明显的延迟：原来每次起一个 PowerShell 跑一段脚本（冷启动一秒多，
//! 还要加载 Windows Forms），这里一下都不起。

use clipboard_win::formats::{self, Bitmap, FileList, RawData};
use clipboard_win::{get_clipboard, is_format_avail, register_format};

/// 剪贴板里的字；没有字的是 `None`。
pub(super) fn text() -> Option<String> {
    clipboard_win::get_clipboard_string().ok()
}

/// 把字放进剪贴板（先清掉原来的）；放成了是 `true`。
pub(super) fn write(text: &str) -> bool {
    clipboard_win::set_clipboard_string(text).is_ok()
}

/// 复制的文件：路径，一行一个；不是的是 `None`。
pub(super) fn files() -> Option<String> {
    if !is_format_avail(formats::CF_HDROP) {
        return None;
    }
    let list: Vec<String> = get_clipboard(FileList).ok()?;
    (!list.is_empty()).then(|| list.join("\n"))
}

/// 剪贴板里的图（PNG）：复制的是文件的不算；有注册的 `PNG` 的原样用，只有位图的换成 PNG。
pub(super) fn image() -> Option<Vec<u8>> {
    if is_format_avail(formats::CF_HDROP) {
        return None;
    }
    if let Some(png) = register_format("PNG").filter(|id| is_format_avail(id.get())) {
        let bytes: Vec<u8> = get_clipboard(RawData(png.get())).ok()?;
        if bytes.starts_with(b"\x89PNG") {
            return Some(bytes);
        }
    }
    let bitmap = [formats::CF_BITMAP, formats::CF_DIB, formats::CF_DIBV5];
    if !bitmap.into_iter().any(is_format_avail) {
        return None;
    }
    let bmp: Vec<u8> = get_clipboard(Bitmap).ok()?;
    super::bitmap::to_png(&bmp)
}
