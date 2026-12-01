//! LiteMiyu 装的那一份（蓝图 `shellhook.md`「LiteMiyu 那一份」）：bash、zsh 启动文件里 `litemiyu shellhook` 那对记号之间的
//! 一段，fish 的 `conf.d/litemiyu-shellhook.fish`。两份都接管回车，在 shell 里说一句会发两遍：装之前先认出来，照情况问要不要
//! 替换、印出命令，或者停用它（先调它自己的 `uninstall`，调不成、程序不在的自己备份再剪掉）。只认它自己写的记号和固定的
//! 位置，认不出的一律不碰；照字节处理，那一段以外的字节一个不动。

use std::ffi::OsStr;
use std::fs;
use std::io::{self, BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::backup::{backup, free};
use super::install;
use super::marks::{Block, scan, strip};
use super::old::Said;
use super::shells::Shell;
use super::words::{Words, fill};

/// LiteMiyu 那一段的开头、fish 那个文件的第一行。
const MARK: &str = "# >>> litemiyu shellhook >>>";
/// LiteMiyu 那一段的结尾。
const END: &str = "# <<< litemiyu shellhook <<<";
/// LiteMiyu 的 fish 文件，和这边的 `miyu-shellhook.fish` 在同一个 `conf.d` 里。
const FISH_FILE: &str = "litemiyu-shellhook.fish";
/// LiteMiyu 的程序。
const PROGRAM: &str = "litemiyu";
/// 自己停用时备份名后面加的这一截（`.bashrc.litemiyu-hook.bak`）：fish 的改名成这个以后不以 `.fish` 结尾，fish 不读它。
const SUFFIX: &str = ".litemiyu-hook.bak";

/// 发现了 LiteMiyu 那一份时怎么定。
pub enum Mode<'a> {
    /// 标准输入是终端：问。给的函数印出问题、读回人的回答。
    Ask(&'a mut dyn FnMut(&str) -> io::Result<String>),
    /// 脚本里调的：不装，印出能复制的命令。
    Script,
    /// 首次引导：不装，交回让界面给「替换并安装」的那一句。
    Setup,
}

/// 装之前要知道的。
pub struct Ask<'a> {
    /// `--replace`、引导里选了「替换并安装」：不问，停用再装。
    pub replace: bool,
    /// PATH 上的 `litemiyu`（[`on_path`]）；不在的是 `None`，不问、直接停用。
    pub program: Option<PathBuf>,
    /// 装的时候写了 `--program` 的：印给人复制的命令里照样带上。
    pub given: Option<&'a Path>,
    pub mode: Mode<'a>,
}

/// 定下来了。
pub enum Settled {
    /// 本来就没有、已经停用了：照常装。停用时说的话一处一行。
    Go(Vec<Said>),
    /// 不装：给人看的话（几行，最后一行说怎么办）。
    Stop(String),
}

/// 一处 LiteMiyu 装过的地方。
struct Spot {
    path: PathBuf,
    seen: Seen,
}

enum Seen {
    /// 启动文件（`text` 是读到的整份）：几段，和只有开头没有结尾的那几行（从 1 起）。
    Blocks {
        text: Vec<u8>,
        blocks: Vec<Block>,
        orphans: Vec<usize>,
    },
    /// fish 的那个文件，第一行是开头的记号。
    File,
}

/// 命令行的 `install` 用的：标准输入是终端的问，不是的印命令。`given` 是写了 `--program` 时那个程序。交回停用时说的话；
/// 不装的交回错误，话就是错误的内容（命令行印到标准错误，退出码 1）。
///
/// # Errors
///
/// 不装（人没答应、脚本里调的、停用不成）；读写失败。
pub fn from_cli(
    shell: Shell,
    env: &impl Fn(&str) -> Option<String>,
    replace: bool,
    given: Option<&Path>,
    words: &Words,
) -> io::Result<Vec<Said>> {
    let mut answer = |question: &str| {
        let mut err = io::stderr();
        write!(err, "{question}")?;
        err.flush()?;
        let mut line = String::new();
        io::stdin().lock().read_line(&mut line)?;
        Ok(line)
    };
    let mode = if io::stdin().is_terminal() {
        Mode::Ask(&mut answer)
    } else {
        Mode::Script
    };
    let ask = Ask {
        replace,
        program: on_path(std::env::var_os("PATH").as_deref()),
        given,
        mode,
    };
    match settle(shell, env, ask, words)? {
        Settled::Go(said) => Ok(said),
        Settled::Stop(text) => Err(io::Error::other(text)),
    }
}

/// 装进 `shell` 以前办 LiteMiyu 那一份（蓝图「LiteMiyu 那一份」第 2 条）：没有的、`--replace` 的、程序不在的、答应了的
/// 停用以后交回 [`Settled::Go`]，别的交回 [`Settled::Stop`]。
///
/// # Errors
///
/// 读启动文件失败、问不成。
pub fn settle(
    shell: Shell,
    env: &impl Fn(&str) -> Option<String>,
    ask: Ask<'_>,
    words: &Words,
) -> io::Result<Settled> {
    let spots = find(shell, env)?;
    if spots.is_empty() || mine_is_foreign(shell, env)? {
        return Ok(Settled::Go(Vec::new()));
    }
    // 只有开头没有结尾的：剪不准，它自己的 `uninstall` 也剪不了（要结尾的记号）。不动、不装，先不问。
    let unclosed: Vec<String> = spots
        .iter()
        .flat_map(|spot| unclosed(spot, words))
        .collect();
    if !unclosed.is_empty() {
        return Ok(Settled::Stop(unclosed.join("\n")));
    }
    let found = spots
        .iter()
        .flat_map(|spot| found(spot, words))
        .collect::<Vec<_>>()
        .join("\n");
    let commands = Commands::new(shell, ask.given);
    let mut said = Vec::new();
    match (ask.replace, &ask.program, ask.mode) {
        (true, _, _) => {}
        (false, None, _) => said.push(Said::done(words.lite_no_program.clone())),
        (false, Some(_), Mode::Ask(answer)) => {
            if !yes(&answer(&format!("{found}\n{}", words.lite_ask))?) {
                let text = fill(&words.lite_declined, &[("replace", &commands.replace)]);
                return Ok(Settled::Stop(text));
            }
        }
        (false, Some(_), Mode::Script) => {
            let values = [
                ("uninstall", commands.uninstall.as_str()),
                ("install", commands.install.as_str()),
                ("replace", commands.replace.as_str()),
            ];
            let text = fill(&words.lite_commands, &values);
            return Ok(Settled::Stop(format!("{found}\n{text}")));
        }
        (false, Some(_), Mode::Setup) => {
            let text = fill(&words.lite_setup, &[("choice", &words.lite_choice)]);
            return Ok(Settled::Stop(format!("{found}\n{text}")));
        }
    }
    retire(shell, env, ask.program.as_deref(), spots, words, said)
}

/// fish 这边那个文件不是自己写的：新的装不上，LiteMiyu 那一份也不动（不然两份都没了），交给装的那一步照常报。
fn mine_is_foreign(shell: Shell, env: &impl Fn(&str) -> Option<String>) -> io::Result<bool> {
    match shell.target(env) {
        Some(target) if shell == Shell::Fish => {
            Ok(install::found(shell, &target)? == install::Found::Foreign)
        }
        _ => Ok(false),
    }
}

/// 这种 shell 里有没有 LiteMiyu 那一份（引导列 shell 时用）：读不了的当没有。
pub fn present(shell: Shell, env: &impl Fn(&str) -> Option<String>) -> bool {
    find(shell, env).is_ok_and(|spots| !spots.is_empty())
}

/// PATH（`path`）上的 `litemiyu`（Windows 上照 `.exe` 找）；不在的是 `None`。
pub fn on_path(path: Option<&OsStr>) -> Option<PathBuf> {
    let name = if cfg!(windows) {
        format!("{PROGRAM}.exe")
    } else {
        PROGRAM.to_string()
    };
    std::env::split_paths(path?)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(&name))
        .find(|file| file.is_file())
}

/// 给人复制的三条命令。
struct Commands {
    uninstall: String,
    install: String,
    replace: String,
}

impl Commands {
    fn new(shell: Shell, given: Option<&Path>) -> Self {
        let name = shell.name();
        let mut install = format!("miyu shellhook install --shell {name}");
        if let Some(program) = given {
            install.push_str(&format!(" --program {}", shell.quote(program)));
        }
        Self {
            uninstall: format!("{PROGRAM} shellhook uninstall --shell {name}"),
            replace: format!("{install} --replace"),
            install,
        }
    }
}

/// 答的是不是「是」：`y`、`yes`，不分大小写，两头的空白不算。
fn yes(reply: &str) -> bool {
    matches!(reply.trim().to_ascii_lowercase().as_str(), "y" | "yes")
}

/// 这种 shell 里 LiteMiyu 装过的地方（蓝图第 1 条）：bash、zsh 是这边也装进去的那个启动文件，fish 是同一个 `conf.d` 里它的
/// 那个文件。PowerShell LiteMiyu 不装。
fn find(shell: Shell, env: &impl Fn(&str) -> Option<String>) -> io::Result<Vec<Spot>> {
    let Some(target) = (!shell.powershell()).then(|| shell.target(env)).flatten() else {
        return Ok(Vec::new());
    };
    if shell == Shell::Fish {
        let path = target.with_file_name(FISH_FILE);
        let ours = install::read(&path)?.is_some_and(|text| text.starts_with(MARK.as_bytes()));
        return Ok(ours
            .then_some(Spot {
                path,
                seen: Seen::File,
            })
            .into_iter()
            .collect());
    }
    let Some(text) = install::read(&target)? else {
        return Ok(Vec::new());
    };
    let (blocks, orphans) = scan(&text, MARK, END);
    if blocks.is_empty() && orphans.is_empty() {
        return Ok(Vec::new());
    }
    Ok(vec![Spot {
        path: target,
        seen: Seen::Blocks {
            text,
            blocks,
            orphans,
        },
    }])
}

/// 停用：程序在的先调它的 `uninstall`，再看一遍；还在的（程序不在、调不成）自己停用。有一处停不了的不装。
fn retire(
    shell: Shell,
    env: &impl Fn(&str) -> Option<String>,
    program: Option<&Path>,
    spots: Vec<Spot>,
    words: &Words,
    mut said: Vec<Said>,
) -> io::Result<Settled> {
    let mut spots = spots;
    if let Some(program) = program {
        let command = Commands::new(shell, None).uninstall;
        match run(program, shell, env) {
            Ok(()) => said.push(Said::done(fill(
                &words.lite_uninstalled,
                &[("command", &command)],
            ))),
            Err(e) => said.push(Said::trouble(fill(
                &words.lite_uninstall_failed,
                &[("command", &command), ("reason", &e.to_string())],
            ))),
        }
        spots = find(shell, env)?;
    }
    let mut stop = Vec::new();
    for spot in spots {
        match cut(spot, words) {
            Ok(lines) => said.extend(lines.into_iter().map(Said::done)),
            Err(line) => stop.push(line),
        }
    }
    if stop.is_empty() {
        return Ok(Settled::Go(said));
    }
    let lines: Vec<String> = said.into_iter().map(|said| said.text).chain(stop).collect();
    Ok(Settled::Stop(lines.join("\n")))
}

/// 调 `litemiyu shellhook uninstall --shell <名字>`：标准输入接空，认路径的几个环境变量给它这边用的那一份。退出码不是 0
/// 的交回它说的话。
fn run(program: &Path, shell: Shell, env: &impl Fn(&str) -> Option<String>) -> io::Result<()> {
    let mut command = Command::new(program);
    command
        .args(["shellhook", "uninstall", "--shell", shell.name()])
        .stdin(Stdio::null());
    for name in ["HOME", "XDG_CONFIG_HOME", "ZDOTDIR"] {
        if let Some(value) = env(name) {
            command.env(name, value);
        } else {
            command.env_remove(name);
        }
    }
    let out = command.output()?;
    if out.status.success() {
        return Ok(());
    }
    let told = String::from_utf8_lossy(&out.stderr).trim().to_string();
    Err(io::Error::other(if told.is_empty() {
        out.status.to_string()
    } else {
        told
    }))
}

/// 自己停用一处：启动文件先整份备份、再去掉那几段（一段一行）；fish 的文件改名。停不了的交回那一句（原样没动）。
fn cut(spot: Spot, words: &Words) -> Result<Vec<String>, String> {
    let shown = spot.path.display().to_string();
    let failed = |e: io::Error| {
        fill(
            &words.lite_failed,
            &[("path", &shown), ("reason", &e.to_string())],
        )
    };
    match spot.seen {
        Seen::File => {
            let moved = free(&spot.path, SUFFIX).and_then(|to| {
                fs::rename(&spot.path, &to)?;
                Ok(to)
            });
            let to = moved.map_err(failed)?.display().to_string();
            Ok(vec![fill(
                &words.lite_moved,
                &[("path", &shown), ("backup", &to)],
            )])
        }
        Seen::Blocks { text, blocks, .. } => {
            let kept = backup(&spot.path, &text, SUFFIX, words).map_err(failed)?;
            let kept = kept.display().to_string();
            install::write(&spot.path, &strip(&text, &blocks)).map_err(|e| {
                fill(
                    &words.lite_failed_kept,
                    &[
                        ("path", &shown),
                        ("reason", &e.to_string()),
                        ("backup", &kept),
                    ],
                )
            })?;
            Ok(blocks
                .iter()
                .map(|block| {
                    fill(
                        &words.lite_cut,
                        &[
                            ("path", &shown),
                            ("first", &block.first.to_string()),
                            ("last", &block.last.to_string()),
                            ("backup", &kept),
                        ],
                    )
                })
                .collect())
        }
    }
}

/// 发现在哪：一段一行、fish 的文件一行。
fn found(spot: &Spot, words: &Words) -> Vec<String> {
    let shown = spot.path.display().to_string();
    match &spot.seen {
        Seen::File => vec![fill(&words.lite_found_file, &[("path", &shown)])],
        Seen::Blocks { blocks, .. } => blocks
            .iter()
            .map(|block| {
                fill(
                    &words.lite_found_block,
                    &[
                        ("path", &shown),
                        ("first", &block.first.to_string()),
                        ("last", &block.last.to_string()),
                    ],
                )
            })
            .collect(),
    }
}

/// 只有开头没有结尾的那几行：一行一句。
fn unclosed(spot: &Spot, words: &Words) -> Vec<String> {
    let shown = spot.path.display().to_string();
    match &spot.seen {
        Seen::File => Vec::new(),
        Seen::Blocks { orphans, .. } => orphans
            .iter()
            .map(|line| {
                fill(
                    &words.lite_unclosed,
                    &[("path", &shown), ("line", &line.to_string())],
                )
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests;
