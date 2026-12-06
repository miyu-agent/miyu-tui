//! `miyu shellhook doctor`（设计 22 第七节：给人用的四个命令之一）：一条一条查装好了没有、用得起来没有，有问题的说一句
//! 怎么修。查的是：装进了哪几个 shell（同 `status`）；连得上核心没有；终端是不是真彩色、问不问得到终端的颜色（问不到的
//! 跟随终端只用 16 色）；`Ctrl+V` 读剪贴板的命令在不在。不改任何东西、不开会话。

use std::io::{self, IsTerminal};
use std::process::ExitCode;
use std::time::Duration;

use super::words::{Words, fill};
use crate::core::{Head, Start, Update};

/// 连核心最多等多久：没在跑的要先拉起来。
const CORE_WAIT: Duration = Duration::from_secs(15);

/// 查一遍，印出来；有一条不好的退出码 1。
///
/// # Errors
///
/// 写终端失败、读配置失败。
pub fn run(words: &Words) -> io::Result<ExitCode> {
    super::install::status(words)?;
    let mut good = true;
    let mut say = |ok: bool, text: String| {
        good &= ok;
        let mark = if ok {
            &words.doctor_ok
        } else {
            &words.doctor_bad
        };
        println!("{mark} {text}");
    };
    match core() {
        Ok(()) => say(true, words.doctor_core_ok.clone()),
        // 核心起不来：照界面的语言写核心那一整句，不套「连不上核心」（2026-11-17 项目主人定）。
        Err(Unreached::Said(said)) => say(false, said),
        Err(Unreached::Other(reason)) => {
            say(false, fill(&words.doctor_core_bad, &[("reason", &reason)]))
        }
    }
    let depth = crate::theme::Depth::detect(|name| std::env::var(name).ok());
    let truecolor = depth == crate::theme::Depth::True;
    say(
        truecolor,
        if truecolor {
            words.doctor_truecolor_ok.clone()
        } else {
            words.doctor_truecolor_bad.clone()
        },
    );
    // 字色底色、16 色分开报（2026-12-06 主人在 Omarchy 上取不到终端颜色：原来合成一项，分不出哪一半没答）。
    let raw = colors();
    let (ground, count) = raw
        .as_deref()
        .map_or((false, 0), crate::theme::terminal_colors::tally);
    say(
        ground,
        if ground {
            words.doctor_ground_ok.clone()
        } else {
            words.doctor_ground_bad.clone()
        },
    );
    match count {
        16 => say(true, words.doctor_colors_ok.clone()),
        0 => say(false, words.doctor_colors_bad.clone()),
        n => say(
            true,
            fill(&words.doctor_colors_part, &[("count", &n.to_string())]),
        ),
    }
    if std::env::var_os(COLOR_DEBUG).is_some() {
        if !io::stdout().is_terminal() {
            eprintln!("{}", words.doctor_colors_no_tty);
        }
        match raw.as_deref().filter(|r| !r.is_empty()) {
            Some(raw) => eprintln!(
                "{}",
                fill(&words.doctor_colors_raw, &[("raw", &escaped(raw))])
            ),
            None => eprintln!("{}", words.doctor_colors_silent),
        }
    }
    match clipboard() {
        Some(tool) => say(true, fill(&words.doctor_clip_ok, &[("tool", tool)])),
        None => say(
            false,
            fill(
                &words.doctor_clip_bad,
                &[("tools", &crate::clipboard::read_tools().join("/"))],
            ),
        ),
    }
    Ok(if good {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

/// 连不上核心的原因。
enum Unreached {
    /// 核心起不来，照界面的语言说好了的那一整句。
    Said(String),
    /// 别的：原话。
    Other(String),
}

/// 连一次核心（不进会话）：头的配置推来了就算连上。
fn core() -> Result<(), Unreached> {
    let other = |reason: &str| Err(Unreached::Other(reason.to_string()));
    let config = super::say::config().map_err(|e| Unreached::Other(e.to_string()))?;
    let (sender, incoming) = std::sync::mpsc::channel();
    let _core = crate::core::spawn(
        config.layout.reconnect_ms,
        Start::Bare,
        Head::Shellhook,
        move |update| sender.send(update).is_ok(),
    );
    loop {
        match incoming.recv_timeout(CORE_WAIT) {
            Ok(Update::HeadConfig(_)) => return Ok(()),
            Ok(Update::NoCoreBin) => return other("no core program"),
            Ok(Update::Failed(reason)) => return other(&reason),
            Ok(Update::StartRefused(refusal)) => {
                return Err(Unreached::Said(refusal.say(config.language.code())));
            }
            Ok(_) => {}
            Err(_) => return other("no answer"),
        }
    }
}

/// 设了它，`doctor` 把终端对颜色问句的原始回话印到标准错误（主人那台机器上取不到颜色时看终端到底回了什么）。
const COLOR_DEBUG: &str = "MIYU_TUI_COLOR_DEBUG";

/// 问一次终端的字色、底色和 16 色（后面跟 DA1），交回原始回话。标准输入、标准输出不是终端的不问：问句写在标准输出上，
/// 重定向进了文件的终端收不到，原来照「没回话」报（2026-12-07 真机实测撞见）。
fn colors() -> Option<Vec<u8>> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return None;
    }
    ratatui::crossterm::terminal::enable_raw_mode().ok()?;
    let raw = crate::theme::terminal_colors::probe_raw();
    drop(ratatui::crossterm::terminal::disable_raw_mode());
    raw
}

/// 原始回话写成看得见的：ESC 写 `\e`，BEL 写 `\a`，别的控制字符写 `\xNN`，反斜杠写两个（不然 `ESC \` 收尾接着下一句的
/// `ESC ]` 写成 `\e\\e]`，看不出一句在哪儿完）。
fn escaped(raw: &[u8]) -> String {
    String::from_utf8_lossy(raw)
        .chars()
        .map(|c| match c {
            '\x1b' => "\\e".to_string(),
            '\x07' => "\\a".to_string(),
            '\\' => "\\\\".to_string(),
            c if c.is_control() => format!("\\x{:02x}", u32::from(c)),
            c => c.to_string(),
        })
        .collect()
}

/// `Ctrl+V` 读剪贴板用哪个：macOS、Windows 在进程里直接问系统（`clipboard::native_name`）；Linux 照 `clipboard::read` 试的
/// 那几个命令、同一个先后（Wayland 下的 `wl-paste`，再 `xclip`、`xsel`）。都没有的是 `None`。
fn clipboard() -> Option<&'static str> {
    if let Some(name) = crate::clipboard::native_name() {
        return Some(name);
    }
    crate::clipboard::read_tools()
        .into_iter()
        .find(|tool| on_path(tool))
}

/// `PATH` 里有没有这个命令（Windows 上照 `.exe` 找）。
fn on_path(tool: &str) -> bool {
    let file = if cfg!(windows) {
        format!("{tool}.exe")
    } else {
        tool.to_string()
    };
    std::env::var_os("PATH")
        .is_some_and(|path| std::env::split_paths(&path).any(|dir| dir.join(&file).is_file()))
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_raw_reply_is_written_with_visible_control_characters() {
        assert_eq!(
            super::escaped(b"\x1b]11;rgb:1a1a/1b1b/2626\x07\x1b[?62;22c\x01"),
            "\\e]11;rgb:1a1a/1b1b/2626\\a\\e[?62;22c\\x01"
        );
        // ST（`ESC \`）的反斜杠写两个：看得出一句在哪儿完。
        assert_eq!(
            super::escaped(b"\x1b]10;rgb:ff/ff/ff\x1b\\\x1b]11;rgb:0/0/0\x1b\\"),
            r"\e]10;rgb:ff/ff/ff\e\\\e]11;rgb:0/0/0\e\\"
        );
    }
}
