//! 斜杠命令（设计 22 第七节「斜杠命令」，图纸 `shellhook.md`「斜杠命令」）：和终端界面共用一张表（`resources/commands.json`，
//! `commands::Commands::read` 认），作用在终端会话上。在 fish 里敲 `/models`（`say` 先问这里），或者 `miyu shellhook models`。
//! 表里没有的 `/名字` 照一句话交给核心（核心认的命令模板由它办，同终端界面）。
//!
//! 和终端界面不一样的：`config` 打开终端界面的配置页（`--page config`）；`exit`、`shutdown`、`language` 不做；`/clear` 和表里没有的一样整行交给核心。

use std::io::{self, Write};
use std::process::ExitCode;

use crate::commands::Line;
use crate::shellhook::words::{Words, fill};

/// shell 里不做的：退出、停止核心并退出、界面语言（设计 22 第七节，2026-10-20 项目主人定；帮助 2026-10-21 改成照终端界面印出来）。
const SKIPPED: [&str; 3] = ["exit", "shutdown", "language"];

/// `line` 是终端界面的斜杠命令的：办了交回退出码；不是的交回 `None`，照一句话说。
///
/// # Errors
///
/// 读配置、起配置页失败。
pub fn run(
    line: &str,
    words: &Words,
    leftover: Option<&std::path::Path>,
    shell: Option<u32>,
) -> Option<io::Result<ExitCode>> {
    let config = match crate::shellhook::say::config() {
        Ok(config) => config,
        Err(e) => return Some(Err(e)),
    };
    let line = line.trim();
    // shell 里才有的：用终端界面打开终端会话（2026-10-21 项目主人：「有没有可能，用 TUI 方式进入这个终端集成会话」）。
    if line == "/tui" {
        return Some(open_tui(&config, shell));
    }
    let (spec, args) = match config.commands.read(line) {
        Line::Command(spec, args) => (spec, args),
        // 终端界面不收参数、shell 里收的（`/model 名字`：不弹列表直接换）。
        Line::Talk => {
            let name = crate::commands::typed(line)?;
            let spec = config
                .commands
                .find(name)
                .filter(|s| WITH_ARGS.contains(&s.name.as_str()))?;
            let rest = line[1 + name.len()..].trim();
            (spec, (!rest.is_empty()).then_some(rest))
        }
        Line::Unknown => return None,
    };
    if TO_CORE.contains(&spec.name.as_str()) || spec.name == COMPACT {
        return None;
    }
    Some(match spec.name.as_str() {
        "config" => config_page(),
        "undo" => act(crate::shellhook::say::Act::Revert, words, shell),
        "restore" => act(crate::shellhook::say::Act::Unrevert, words, shell),
        "recap" => act(crate::shellhook::say::Act::Recap, words, shell),
        "help" => crate::shellhook::say::pick(crate::shellhook::say::Pick::Help, words, shell),
        "new" => crate::shellhook::say::pick(crate::shellhook::say::Pick::Fresh, words, shell),
        "model" => {
            crate::shellhook::say::pick(crate::shellhook::say::Pick::Model(args), words, shell)
        }
        "theme" => {
            crate::shellhook::say::pick(crate::shellhook::say::Pick::Theme(args), words, shell)
        }
        "effort" => {
            crate::shellhook::say::pick(crate::shellhook::say::Pick::Effort(args), words, shell)
        }
        "sessions" => {
            crate::shellhook::say::pick(crate::shellhook::say::Pick::Sessions, words, shell)
        }
        "status" => crate::shellhook::say::pick(crate::shellhook::say::Pick::Status, words, shell),
        "usage" => crate::shellhook::say::pick(crate::shellhook::say::Pick::Usage, words, shell),
        "edit" => crate::shellhook::say::pick(
            crate::shellhook::say::Pick::Edit(leftover, shell),
            words,
            shell,
        ),
        "persona" => crate::shellhook::say::pick(
            crate::shellhook::say::Pick::Persona(crate::app::new_session::Kind::Persona, args),
            words,
            shell,
        ),
        "preset" => crate::shellhook::say::pick(
            crate::shellhook::say::Pick::Persona(crate::app::new_session::Kind::Preset, args),
            words,
            shell,
        ),
        name if SKIPPED.contains(&name) => tell(&fill(&words.slash_skipped, &[("name", name)])),
        name => tell(&fill(&words.slash_pending, &[("name", name)])),
    })
}

/// 打开终端界面的配置页（同一个程序的 `--page config`），退出了回到 shell。
fn config_page() -> io::Result<ExitCode> {
    let status = std::process::Command::new(std::env::current_exe()?)
        .args(["--page", "config"])
        .status()?;
    Ok(if status.success() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

/// 终端界面也是整行交给核心（`command.run`）的：照说话那样发，印核心的回执（同表里没有的）。
const TO_CORE: [&str; 2] = ["clear", "stop"];

/// 现在就压缩（`session.compact`）：照说话那样画压缩那一轮（进度条、压好了的那一行）。
const COMPACT: &str = "compact";

/// 这一行整行交给核心：终端界面不认的（核心的命令模板、扩展的、`/dream`），和 [`TO_CORE`] 里的。
pub fn to_core(commands: &crate::commands::Commands, line: &str) -> bool {
    match commands.read(line.trim()) {
        Line::Unknown => true,
        Line::Command(spec, _) => TO_CORE.contains(&spec.name.as_str()),
        Line::Talk => false,
    }
}

/// 终端不认的斜杠命令（核心的命令模板、扩展的、打错的）：它的名字，不带 `/`；别的是 `None`（排期第 34 条）。
pub fn unknown(commands: &crate::commands::Commands, line: &str) -> Option<String> {
    let line = line.trim();
    if !matches!(commands.read(line), Line::Unknown) {
        return None;
    }
    let name = line.strip_prefix('/')?.split_whitespace().next()?;
    Some(name.to_string())
}

/// 这一行是 `/compact`：交回给摘要的要求（没写的是 `None`）。不是的交回 `None`。
pub fn compact(commands: &crate::commands::Commands, line: &str) -> Option<Option<String>> {
    match commands.read(line.trim()) {
        Line::Command(spec, args) if spec.name == COMPACT => Some(args.map(str::to_string)),
        _ => None,
    }
}

/// shell 里能接参数、不弹列表直接改的（2026-10-20 项目主人：「直接通过 cli 改也行啊」）。
const WITH_ARGS: [&str; 5] = ["model", "theme", "effort", "persona", "preset"];

/// `/tui`：问到这个终端的终端会话，起同一个程序 `--resume` 它（全屏的终端界面），退出了回到 shell。只问不开：这个终端还没
/// 说过话的照常起全屏，不替它开终端会话（核心 T-22）。
fn open_tui(config: &crate::config::Config, shell: Option<u32>) -> io::Result<ExitCode> {
    let (sender, incoming) = std::sync::mpsc::channel();
    let core = crate::core::spawn(
        config.layout.reconnect_ms,
        crate::core::Start::Bare,
        crate::core::Head::Shellhook,
        move |update| sender.send(update).is_ok(),
    );
    let cwd = std::env::current_dir()
        .ok()
        .map(|d| d.to_string_lossy().into_owned());
    let mut asked = crate::shellhook::say::terminal::Asked {
        key: crate::shellhook::say::terminal::key(shell),
        only_ask: true,
        ..Default::default()
    };
    let ask = |asked: &crate::shellhook::say::terminal::Asked| {
        core.send(crate::core::Command::Ask {
            tag: 1,
            method: "session.terminal",
            params: asked.params(cwd.as_deref()),
        });
    };
    ask(&asked);
    let session = loop {
        match incoming.recv_timeout(std::time::Duration::from_secs(15)) {
            // T-22 以前的核心不认带键、只问不开的问法：照原来的再问一次。
            Ok(crate::core::Update::Answer { tag: 1, result }) if asked.again(&result) => {
                ask(&asked);
            }
            Ok(crate::core::Update::Answer { tag: 1, result }) => match result {
                Ok(found) => break found["session"].as_str().unwrap_or_default().to_string(),
                Err(refusal) => return tell(&refusal.message),
            },
            // 核心起不来的照界面的语言写核心那一整句（2026-11-17 项目主人定）。
            Ok(crate::core::Update::StartRefused(refusal)) => {
                return Err(io::Error::other(refusal.say(config.language.code())));
            }
            Ok(crate::core::Update::NoCoreBin | crate::core::Update::Failed(_)) | Err(_) => {
                return Err(io::Error::other("can't reach the core"));
            }
            Ok(_) => {}
        }
    };
    drop(core);
    let mut tui = std::process::Command::new(std::env::current_exe()?);
    if !session.is_empty() {
        tui.args(["--resume", &session]);
    }
    let status = tui.status()?;
    Ok(if status.success() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

/// 交给核心办一件（`/undo`、`/restore`、`/recap`），照它回的印。
fn act(
    which: crate::shellhook::say::Act,
    words: &Words,
    shell: Option<u32>,
) -> io::Result<ExitCode> {
    crate::shellhook::say::pick(crate::shellhook::say::Pick::Run(which), words, shell)
}

/// 说一句为什么没办，退出码 1。
fn tell(text: &str) -> io::Result<ExitCode> {
    writeln!(io::stderr(), "{text}")?;
    Ok(ExitCode::FAILURE)
}

#[cfg(test)]
mod unknown_tests {
    /// 排期第 34 条：终端不认的命令交回名字（不带 `/`、不带参数）；终端认的、不是命令的交回 `None`。
    #[test]
    fn unknown_names_what_the_terminal_does_not_know() {
        let commands = crate::config::Config::builtin().unwrap().commands;
        assert_eq!(
            super::unknown(&commands, " /sesssions  a b"),
            Some("sesssions".into())
        );
        assert_eq!(super::unknown(&commands, "/sessions"), None);
        assert_eq!(super::unknown(&commands, "说一句"), None);
    }
}
