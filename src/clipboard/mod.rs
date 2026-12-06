//! 剪贴板（蓝图 `tui.md`「按键」`Ctrl+V`、「输入框」第 12 条、「鼠标复制」）：不靠哪一个终端的私有功能，各平台用系统剪贴板
//! （2026-12-02 主人定）。复制在 `write.rs`（系统剪贴板写不了的才发 OSC 52）；读字在 `read.rs`，读图、复制的文件在
//! `image.rs`；macOS、Windows 在进程里直接问系统（`system.rs`），Linux 起 `wl-paste`、`xclip` 这些命令。macOS 上
//! Command+V 贴「访达」复制的文件在 `finder.rs`。

#[cfg(any(target_os = "macos", test))]
mod apple;
mod bitmap;
mod finder;
mod image;
#[cfg(target_os = "macos")]
mod mac_board;
mod read;
mod staging;
mod system;
#[cfg(windows)]
mod windows;
mod write;

pub use finder::pasted_files;
#[cfg(test)]
pub use finder::pasted_files_with;
pub use image::{Picture, keep_image, read_files, read_image, take_image};
pub use read::{Raw, read, read_raw, tools as read_tools};
pub use staging::{Staging, is_staged, root as staging_root};
pub use system::native_name;
pub use write::copy;

/// 这个剪贴板命令能不能起：测试里、测具起的界面里只许起测试自己放的假程序，照 `PATH` 找到真的（会动跑测试那台机器的剪贴板）
/// 当场崩（`notify/system.rs` 的 `guard`）；Windows 上测试里一律不起。平常都能起。
fn allowed(cmd: &str) -> bool {
    crate::notify::guard(cmd)
}
