//! `Ctrl+V` 读系统剪贴板里的图、复制的文件（蓝图 `tui.md`「输入框」第 12 条，2026-10-10 项目主人：「ctrl+shift+V 粘贴文字，
//! ctrl+V 粘贴占位符」）：先看复制的是不是文件（`text/uri-list`，文件管理器里复制的），是的交回那几行，由输入框收成块；
//! 再看有没有图（附了字也照图），有的存一份到给的目录（照内容起名，同一张不存两份），收成附件；都没有的照旧读字。
//!
//! 图（2026-12-06 主人：shell 里 `Ctrl+V` 贴只有 `image/bmp` 的图、读 PNG 失败的图，图的字节被当字插进了命令行，「应该让它
//! 粘贴上」）：剪贴板说有的 `image/*` 都收，核心直接收的四种先挑，别的（BMP、TIFF 这些）读来换成 PNG（`bitmap.rs`）；一种
//! 读不到的等长一点再读一回，再不行换下一种。说有图却怎么都读不出来的是 [`Picture::Failed`]：调的照它提示，不再去读字。
//!
//! macOS、Windows 在进程里直接问系统（`system.rs`；2026-12-02 主人报两边贴截图都慢：macOS 原来起三次 `osascript`，Windows
//! 原来起一次 PowerShell）。Linux 有 Wayland、装了 `wl-paste` 的只问它（`--list-types`），没有 Wayland、没装 `wl-paste` 才问
//! `xclip` 的 `TARGETS`。每个命令最多等一会儿，卡住的放弃（`read.rs`）。

use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::read::{run_bytes, wait};

/// 核心直接收的几种图，先后是挑的先后（别的 `image/*` 排在它们后面，读来换成 PNG）。
const KINDS: [&str; 4] = ["image/png", "image/jpeg", "image/gif", "image/webp"];

/// 叫 `image/*` 却是字的：照字贴。
const TEXT_PICTURES: [&str; 1] = ["image/svg+xml"];

/// 复制的文件那一种。
const FILES: &str = "text/uri-list";

/// 剪贴板里的图读成了什么样（[`take_image`]）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Picture {
    /// 存好的那一份。
    Saved(PathBuf),
    /// 剪贴板里没有图，或者复制的是文件。
    Absent,
    /// 剪贴板说有图，换着读法也读不出来、解不开、存不下。
    Failed,
}

/// 从剪贴板取图取到了什么：核心收的字节和扩展名（不收的格式已经换成了 PNG），没有，读不出来。
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Found {
    Got(Vec<u8>, &'static str),
    Absent,
    Failed,
}

/// 剪贴板里有图（不是复制的文件）的，存进 `dir`。
pub fn take_image(dir: &Path) -> Picture {
    match grab() {
        Found::Got(bytes, ext) => store(dir, &bytes, ext).map_or(Picture::Failed, Picture::Saved),
        Found::Absent => Picture::Absent,
        Found::Failed => Picture::Failed,
    }
}

/// 同 [`take_image`]，只要存好的那一份：没有图、读不出来的都是 `None`。
pub fn read_image(dir: &Path) -> Option<PathBuf> {
    match take_image(dir) {
        Picture::Saved(file) => Some(file),
        Picture::Absent | Picture::Failed => None,
    }
}

/// 读字读出来的不是字（`read.rs` 的 [`super::Raw::Bytes`]：剪贴板没说清有哪几种时，图的原始字节从读字那条路来了）：认得出
/// 是图的照图存进 `dir`，认不出的是 `None`。
pub fn keep_image(dir: &Path, bytes: Vec<u8>) -> Option<PathBuf> {
    let (bytes, ext) = super::bitmap::usable(bytes)?;
    store(dir, &bytes, ext)
}

/// 存一份图，照内容起名（同一张不存两份）。
fn store(dir: &Path, bytes: &[u8], ext: &str) -> Option<PathBuf> {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    let file = dir.join(format!("{:016x}.{ext}", hasher.finish()));
    if !file.is_file() {
        fs::create_dir_all(dir).ok()?;
        fs::write(&file, bytes).ok()?;
    }
    Some(file)
}

/// 剪贴板里是复制的文件：交回 `text/uri-list` 那几行（`file://` 开头，一行一个）；不是的、读不到的交回 `None`。
/// Windows、macOS 是路径一行一个（`windows.rs`、`apple.rs`）。
pub fn read_files() -> Option<String> {
    if let Some(files) = super::system::files() {
        return files;
    }
    // 进程里问不了的 macOS、Windows（测具起的界面）：当没有。
    if cfg!(any(windows, target_os = "macos")) {
        return None;
    }
    linux_files(super::read::wayland(), &System)
}

/// 照这台机器的剪贴板取图。
fn grab() -> Found {
    if let Some(found) = super::system::image() {
        return found;
    }
    if cfg!(any(windows, target_os = "macos")) {
        return Found::Absent;
    }
    linux_image(super::read::wayland(), &System)
}

#[cfg(target_os = "macos")]
/// macOS 剪贴板里的 TIFF 进程里换不成 PNG 的（`apple.rs`）：起一次 `osascript` 要 PNG（AppleScript 替我们转），印出来的
/// 是十六进制。
pub(super) fn tiff_as_png() -> Option<Vec<u8>> {
    if !super::allowed("osascript") {
        return None;
    }
    let out = run_bytes(
        "osascript",
        &["-e", "the clipboard as «class PNGf»"],
        wait(),
    )?;
    mac_png(&String::from_utf8_lossy(&out))
}

/// 跑剪贴板命令（测试里换成假的）。
trait Runner {
    /// 这个命令装了。
    fn has(&self, cmd: &str) -> bool;
    /// 跑一下读输出，最多等 `wait`；失败、卡住的是 `None`。
    fn run(&self, cmd: &str, args: &[&str], wait: Duration) -> Option<Vec<u8>>;
}

/// 真的去跑。
struct System;

impl Runner for System {
    fn has(&self, cmd: &str) -> bool {
        installed(cmd)
    }

    fn run(&self, cmd: &str, args: &[&str], wait: Duration) -> Option<Vec<u8>> {
        if !super::allowed(cmd) {
            return None;
        }
        run_bytes(cmd, args, wait)
    }
}

/// 读一样东西等多久：头一回照平常（[`wait`]），没读到的再读一回、等长一点（大截图一秒不一定交得完）。
fn waits() -> [Duration; 2] {
    [wait(), Duration::from_secs(3)]
}

/// 读一样东西，没读到（失败、卡住、是空的）的照 [`waits`] 再读一回。
fn patiently(run: &dyn Runner, cmd: &str, args: &[&str]) -> Option<Vec<u8>> {
    waits()
        .into_iter()
        .find_map(|wait| run.run(cmd, args, wait).filter(|b| !b.is_empty()))
}

/// 问哪个命令、怎么读一种：有 Wayland、装了 `wl-paste` 的只问它（是字、是空的都不再去问 X11）；没有 Wayland、没装
/// `wl-paste` 才问 X11 的 `xclip`（2026-10-10 项目主人报：复制了磁力链接，`Ctrl+V` 还是粘出一张图——X11 那一侧卡着
/// 旧图）。交回命令、剪贴板说它有的几种（一行一种）、读一种的参数。
type Reader = fn(&str) -> Vec<&str>;

fn offered(wayland: bool, run: &dyn Runner) -> Option<(&'static str, String, Reader)> {
    let (cmd, read, list): (&str, Reader, Vec<&str>) = if wayland && run.has("wl-paste") {
        ("wl-paste", wl_paste, vec!["--list-types"])
    } else {
        ("xclip", xclip, xclip("TARGETS"))
    };
    let types = patiently(run, cmd, &list)?;
    Some((cmd, String::from_utf8_lossy(&types).into_owned(), read))
}

/// Linux 取图：复制的是文件的不算（交给 [`linux_files`]），附了字也照图。挑出来的几种挨个读（[`pictures`]），一种读不到的
/// 再读一回，读到了解不开的换下一种。
fn linux_image(wayland: bool, run: &dyn Runner) -> Found {
    let Some((cmd, types, read)) = offered(wayland, run) else {
        return Found::Absent;
    };
    let wanted = pictures(&types);
    if wanted.is_empty() {
        return Found::Absent;
    }
    wanted
        .into_iter()
        .filter_map(|mime| patiently(run, cmd, &read(mime)))
        .find_map(super::bitmap::usable)
        .map_or(Found::Failed, |(bytes, ext)| Found::Got(bytes, ext))
}

/// Linux 取复制的文件：`text/uri-list` 那几行。
fn linux_files(wayland: bool, run: &dyn Runner) -> Option<String> {
    let (cmd, types, read) = offered(wayland, run)?;
    if !types.lines().any(|t| t.trim() == FILES) {
        return None;
    }
    let bytes = run.run(cmd, &read(FILES), wait())?;
    let text = String::from_utf8_lossy(&bytes).trim().to_string();
    (!text.is_empty()).then_some(text)
}

/// `wl-paste` 读 `mime` 那一种的参数。
fn wl_paste(mime: &str) -> Vec<&str> {
    vec!["--type", mime]
}

/// `xclip` 读剪贴板里 `mime` 那一种（`TARGETS` 是有哪几种）的参数。
fn xclip(mime: &str) -> Vec<&str> {
    vec!["-selection", "clipboard", "-t", mime, "-o"]
}

/// `cmd` 在 `PATH` 里找得到。
fn installed(cmd: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|path| std::env::split_paths(&path).any(|dir| dir.join(cmd).is_file()))
}

/// 剪贴板说它有的几种（一行一种）里挑出要读的图，先后是读的先后：核心直接收的几种照 [`KINDS`]，再是别的 `image/*`
/// （照剪贴板给的先后）。附了字也挑（`Ctrl+V` 贴占位符，字用 `Ctrl+Shift+V`）；复制的是文件的不挑（文件照文件收）。
fn pictures(types: &str) -> Vec<&str> {
    let have: Vec<&str> = types.lines().map(str::trim).collect();
    if have.contains(&FILES) {
        return Vec::new();
    }
    let mut out: Vec<&str> = KINDS.into_iter().filter(|k| have.contains(k)).collect();
    out.extend(
        have.iter().copied().filter(|t| {
            t.starts_with("image/") && !KINDS.contains(t) && !TEXT_PICTURES.contains(t)
        }),
    );
    out
}

/// `osascript` 取出来的是 `«data PNGf89504E47…»`：取出十六进制那一截换成字节；不是图的是 `None`。
#[cfg(any(target_os = "macos", test))]
fn mac_png(out: &str) -> Option<Vec<u8>> {
    let hex = out.trim().strip_prefix("«data PNGf")?.strip_suffix('»')?;
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok())
        .collect()
}

#[cfg(test)]
mod tests;
