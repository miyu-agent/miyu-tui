//! 问终端的颜色、读它的回话（从 `mod.rs` 分出来）：OSC 4 问 16 色，OSC 10、11 问字色、底色，后面跟一句 DA1（不认的终端
//! 先答 DA1，当场知道问不到）。照 `ratatui-image` 问图的协议的读法轮询标准输入（macOS 轮询不了 `/dev/tty`），Windows 照 crossterm 的按键事件拼回回话。

use std::time::Duration;

use super::{Colors, Ground};

/// 只问 16 色（起来时；字色、底色另由 `terminal-colorsaurus` 问）。
pub(super) fn sixteen_query() -> String {
    let mut query = colors_query();
    query.push_str("\x1b[c");
    query
}

/// 0 到 15 号一号一句。
fn colors_query() -> String {
    (0..16).map(|n| format!("\x1b]4;{n};?\x1b\\")).collect()
}

/// 字色、底色、16 色一次问全，不带 DA1（拿回焦点再问时）：Unix 上回话由读按键的线程截下（`reader/replies.rs`），
/// 不用等它答完。
pub(super) fn again_query() -> String {
    let mut query = String::from("\x1b]10;?\x1b\\\x1b]11;?\x1b\\");
    query.push_str(&colors_query());
    query
}

/// 字色、底色、16 色一次问全，后面跟 DA1（Windows 拿回焦点再问时，停下读按键自己读到 DA1 答了为止；`shellhook doctor`
/// 诊断时也照它问）。
pub(super) fn all_query() -> String {
    let mut query = again_query();
    query.push_str("\x1b[c");
    query
}

/// 是颜色的回话：`ESC ]` 和收尾中间的字是 `4;`、`10;`、`11;` 打头的。
pub(super) fn is_color(reply: &str) -> bool {
    ["4;", "10;", "11;"]
        .iter()
        .any(|head| reply.starts_with(head))
}

/// 有的终端只答一部分（2026-12-06 主人在 Omarchy 上取不到终端颜色，原来 16 个少一个就整个不要）：缺的照 Tokyo Night（终端的
/// 兜底配色，`resources/themes/tokyonight-night.json` 同源）的 16 色补。
const FILL: Colors = [
    (0x15, 0x16, 0x1e),
    (0xf7, 0x76, 0x8e),
    (0x9e, 0xce, 0x6a),
    (0xe0, 0xaf, 0x68),
    (0x7a, 0xa2, 0xf7),
    (0xbb, 0x9a, 0xf7),
    (0x7d, 0xcf, 0xff),
    (0xa9, 0xb1, 0xd6),
    (0x41, 0x48, 0x68),
    (0xf7, 0x76, 0x8e),
    (0x9e, 0xce, 0x6a),
    (0xe0, 0xaf, 0x68),
    (0x7a, 0xa2, 0xf7),
    (0xbb, 0x9a, 0xf7),
    (0x7d, 0xcf, 0xff),
    (0xc0, 0xca, 0xf5),
];

/// 终端的回话：`ESC ] 4 ; 序号 ; rgb:RRRR/GGGG/BBBB` 后面跟 BEL 或 `ESC \`，一个颜色一句。一个通道 1 到 4 位十六进制。
/// 16 个都答了才算（拿回焦点再问时一句句截下来的，到齐了才盖上，免得一句一换）。
pub(super) fn sixteen(got: &[u8]) -> Option<Colors> {
    let mut colors = [(0, 0, 0); 16];
    for (slot, color) in colors.iter_mut().zip(each(got)) {
        *slot = color?;
    }
    Some(colors)
}

/// 答完了（DA1 到了）再看：答了几个用几个，缺的照 [`FILL`] 补；一个都没答的是 `None`。
pub(super) fn sixteen_some(got: &[u8]) -> Option<Colors> {
    let found = each(got);
    if found.iter().all(Option::is_none) {
        return None;
    }
    let mut colors = FILL;
    for (slot, color) in colors.iter_mut().zip(found) {
        if let Some(color) = color {
            *slot = color;
        }
    }
    Some(colors)
}

/// 16 色答了几个。
pub(super) fn count(got: &[u8]) -> usize {
    each(got).iter().flatten().count()
}

/// 每一号答的颜色。
fn each(got: &[u8]) -> [Option<(u8, u8, u8)>; 16] {
    let text = String::from_utf8_lossy(got);
    let mut found = [None; 16];
    for part in text.split("\x1b]4;").skip(1) {
        let Some((n, spec)) = body(part).split_once(';') else {
            continue;
        };
        let (Ok(n), Some(color)) = (n.parse::<usize>(), spec_rgb(spec)) else {
            continue;
        };
        if let Some(slot) = found.get_mut(n) {
            *slot = Some(color);
        }
    }
    found
}

/// 字色、底色的回话：`ESC ] 10 ; rgb:…`、`ESC ] 11 ; rgb:…`，两句都答了才算；深浅照 `terminal-colorsaurus` 的看法。
pub(super) fn ground(got: &[u8]) -> Option<Ground> {
    let text = String::from_utf8_lossy(got);
    let one = |head: &str| {
        let part = text.split(head).nth(1)?;
        spec_rgb(body(part))
    };
    let (fg, bg) = (one("\x1b]10;")?, one("\x1b]11;")?);
    Some(Ground {
        fg,
        bg,
        dark: dark(fg, bg),
    })
}

/// 一句回话到 BEL 或 `ESC \` 为止。
fn body(part: &str) -> &str {
    let end = part.find(['\x07', '\x1b']).unwrap_or(part.len());
    &part[..end]
}

/// 底比字暗：照 `terminal-colorsaurus` 的 `ColorPalette::theme_mode`（起来时照它判的，再问时一个判法）。
fn dark(fg: (u8, u8, u8), bg: (u8, u8, u8)) -> bool {
    let light = |(r, g, b): (u8, u8, u8)| {
        let wide = |c: u8| u16::from(c) * 257;
        terminal_colorsaurus::Color::rgb(wide(r), wide(g), wide(b)).perceived_lightness()
    };
    let (fg, bg) = (light(fg), light(bg));
    if bg < fg {
        true
    } else {
        !(bg > fg || bg > 0.5)
    }
}

/// `rgb:RR/GG/BB` 这类写法（`rgba:` 的透明度不要）。
fn spec_rgb(spec: &str) -> Option<(u8, u8, u8)> {
    let channels = spec
        .strip_prefix("rgb:")
        .or_else(|| spec.strip_prefix("rgba:"))?;
    let mut parts = channels.split('/').map(channel);
    Some((parts.next()??, parts.next()??, parts.next()??))
}

/// 一个通道：几位十六进制都换成 0 到 255。
fn channel(hex: &str) -> Option<u8> {
    let digits = u32::try_from(hex.len())
        .ok()
        .filter(|n| (1..=4).contains(n))?;
    let value = u32::from_str_radix(hex, 16).ok()?;
    let max = 16u32.pow(digits) - 1;
    u8::try_from((value * 255 + max / 2) / max).ok()
}

/// 终端答完了：DA1 的回话（`ESC [ ? … c`）到了。只有问的那边（Unix）用。
#[cfg(any(unix, windows, test))]
fn answered(got: &[u8]) -> bool {
    got.windows(3)
        .position(|w| w == b"\x1b[?")
        .is_some_and(|at| got[at..].contains(&b'c'))
}

/// 写问句、读回话，直到 DA1 答了；超时、读不成、标准输入不是终端的是 `None`。
/// 只写问句，不等回话（回话由读按键的线程截下）。标准输出不是终端的不写。
#[cfg(unix)]
pub(super) fn send(query: &str) -> std::io::Result<()> {
    use std::io::{IsTerminal, Write};

    let mut out = std::io::stdout();
    if !out.is_terminal() {
        return Ok(());
    }
    out.write_all(query.as_bytes())?;
    out.flush()
}

#[cfg(unix)]
pub(super) fn ask(query: &str, wait: Duration) -> Option<Vec<u8>> {
    use std::io::{IsTerminal, Write};
    use std::time::Instant;

    use rustix::event::{PollFd, PollFlags, Timespec, poll};
    use rustix::fd::AsFd;

    let stdin = std::io::stdin();
    if !stdin.is_terminal() {
        return None;
    }
    let mut out = std::io::stdout();
    out.write_all(query.as_bytes()).ok()?;
    out.flush().ok()?;
    let fd = stdin.as_fd();
    let end = Instant::now() + wait;
    let mut got = Vec::new();
    let mut chunk = [0u8; 512];
    while !answered(&got) {
        let left = Timespec::try_from(end.checked_duration_since(Instant::now())?).ok()?;
        let mut fds = [PollFd::new(&fd, PollFlags::IN)];
        if poll(&mut fds, Some(&left)).ok()? == 0 {
            return None;
        }
        // 用 rustix 的读：std 的读自己攒着，轮询会以为没有了。
        let n = rustix::io::read(fd, &mut chunk).ok()?;
        if n == 0 {
            return None;
        }
        got.extend_from_slice(&chunk[..n]);
    }
    Some(got)
}

/// Windows：照 crossterm 的事件读回话（2026-10-23 项目主人在 Windows Terminal 里看 shellhook：跟随终端的配色问不到 16 色，
/// 退回主题文件里的「蓝」，粗体的蓝暗得难看）。终端的回话在 Windows 上一个字一个按键事件进来：照字拼回字节，`Esc` 是
/// ESC，`Ctrl+字母` 是那个控制字符（BEL 是 `Ctrl+G`）。不写 unsafe：等输入用 crossterm 的 `poll`。问的时候开控制台的「虚拟终端
/// 输入」：不开的，终端的回话被控制台吞掉（同一天：Windows Terminal 1.24 认 OSC 4，跟随终端的配色照旧问不到）。
#[cfg(windows)]
pub(super) fn ask(query: &str, wait: Duration) -> Option<Vec<u8>> {
    use std::io::{IsTerminal, Write};
    use std::time::Instant;

    use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};

    if !std::io::stdout().is_terminal() {
        return None;
    }
    let _vt = VtInput::on();
    let mut out = std::io::stdout();
    out.write_all(query.as_bytes()).ok()?;
    out.flush().ok()?;
    let end = Instant::now() + wait;
    let mut got = Rebuilt::default();
    while !answered(&got.bytes) {
        let left = end.checked_duration_since(Instant::now())?;
        if !event::poll(left).ok()? {
            return None;
        }
        let Event::Key(key) = event::read().ok()? else {
            continue;
        };
        if key.kind == KeyEventKind::Release {
            continue;
        }
        match key.code {
            KeyCode::Esc => got.push(0x1b),
            KeyCode::Char(c)
                if key.modifiers.contains(KeyModifiers::CONTROL) && c.is_ascii_alphabetic() =>
            {
                got.push(c.to_ascii_lowercase() as u8 - b'a' + 1);
            }
            KeyCode::Char(c) => {
                // ESC 后面紧跟的字，crossterm 可能读成 Alt+那个字。
                if key.modifiers.contains(KeyModifiers::ALT) {
                    got.push(0x1b);
                }
                got.push_char(c);
            }
            _ => {}
        }
    }
    Some(got.bytes)
}

/// 照按键事件拼回终端的回话。Windows 上回话打头的 ESC 读不到（2026-10-24 在虚拟机里记下的：DA1 的回话头一个事件就是 `[`），
/// 照回话的样子补上：一句回话开头的 `]`、`[`，OSC 结尾 ST 的 `\`，前面不是 ESC 的补一个。回话里别处没有这几个字
/// （`rgb:RRRR/GGGG/BBBB`、DA1 的数字和分号），补不错。
#[cfg(any(windows, test))]
#[derive(Default)]
struct Rebuilt {
    bytes: Vec<u8>,
    /// 在一句 OSC 回话里（`]` 以后，BEL、ST 以前）。
    in_osc: bool,
}

#[cfg(any(windows, test))]
impl Rebuilt {
    fn push(&mut self, byte: u8) {
        let last = self.bytes.last().copied();
        let after_esc = last == Some(0x1b);
        // 一句回话开头：最前面，或者上一句刚结束（BEL、ST 的 `\`、DA1 的 `c`）。
        let starts = matches!(last, None | Some(0x07 | b'\\' | b'c')) && !self.in_osc;
        match byte {
            b']' | b'[' if starts && !after_esc => self.bytes.push(0x1b),
            b'\\' if self.in_osc && !after_esc => self.bytes.push(0x1b),
            _ => {}
        }
        match byte {
            b']' if starts || after_esc => self.in_osc = true,
            0x07 | b'\\' if self.in_osc => self.in_osc = false,
            _ => {}
        }
        self.bytes.push(byte);
    }

    fn push_char(&mut self, c: char) {
        let mut buf = [0u8; 4];
        for &byte in c.encode_utf8(&mut buf).as_bytes() {
            self.push(byte);
        }
    }
}

/// 问的这一会儿开着控制台的「虚拟终端输入」，丢掉时照原来的设回去。
#[cfg(windows)]
struct VtInput {
    console: crossterm_winapi::ConsoleMode,
    before: u32,
}

#[cfg(windows)]
impl VtInput {
    /// `ENABLE_VIRTUAL_TERMINAL_INPUT`。
    const FLAG: u32 = 0x0200;

    fn on() -> Option<Self> {
        let console = crossterm_winapi::ConsoleMode::from(
            crossterm_winapi::Handle::current_in_handle().ok()?,
        );
        let before = console.mode().ok()?;
        console.set_mode(before | Self::FLAG).ok()?;
        Some(Self { console, before })
    }
}

#[cfg(windows)]
impl Drop for VtInput {
    fn drop(&mut self) {
        drop(self.console.set_mode(self.before));
    }
}

#[cfg(not(any(unix, windows)))]
pub(super) fn ask(_: &str, _: Duration) -> Option<Vec<u8>> {
    None
}

#[cfg(test)]
mod tests;
