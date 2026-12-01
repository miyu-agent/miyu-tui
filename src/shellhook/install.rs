//! 装进 shell、删掉、看装没装（设计 22 第七节）：fish 是 conf.d 下自己的一个文件，bash、zsh 是启动文件里带记号的一段；
//! 装进去的只有调 `shellhook script` 的一行，升级以后自动是新的。不是自己写的文件不动（设计 27）；启动文件是符号链接的
//! 顺着链接写，不把链接换成普通文件（旧版出过这个事）。

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::shells::{self, Shell};
use super::words::{Words, fill};

/// fish 那个文件的第一行、bash 和 zsh 那一段的开头：认它是不是自己写的。
const MARK: &str = "# >>> miyu shellhook >>>";
/// bash、zsh 那一段的结尾。
const END: &str = "# <<< miyu shellhook <<<";

/// 装好了的一份是什么样。
#[derive(Debug, PartialEq, Eq)]
pub enum Found {
    /// 没装。
    Missing,
    /// 自己写的，调的是这个程序（读不出来的是 `None`）。
    Ours(Option<PathBuf>),
    /// fish 的那个文件在，却不是自己写的。
    Foreign,
}

/// 装完是哪一种。
#[derive(Debug, PartialEq, Eq)]
pub enum Done {
    /// 新装的。
    Installed,
    /// 原来就有，换成了这一份。
    Updated,
    /// fish 的文件不是自己写的，没动。
    Foreign,
}

/// 装进 `shell`：调 `program`，没给的照默认（[`default_program`]）。LiteMiyu 的那一份也在的先照 `replace`（`--replace`）
/// 问、停用或者不装（`lite.rs`）。
///
/// # Errors
///
/// 读写文件失败、找不到程序、LiteMiyu 的那一份还在（话里说怎么办）。
pub fn install(
    shell: Shell,
    program: Option<PathBuf>,
    replace: bool,
    words: &Words,
) -> io::Result<()> {
    let env = |name: &str| std::env::var(name).ok();
    let path = shell.target(&env).ok_or_else(no_home)?;
    let given = program.is_some();
    let program = match program {
        Some(program) => std::path::absolute(program)?,
        None => default_program()?,
    };
    if !program.is_file() {
        let program = program.display().to_string();
        return Err(io::Error::other(fill(
            &words.no_program,
            &[("program", &program)],
        )));
    }
    // 停用 LiteMiyu 那一份的话先印（蓝图「LiteMiyu 那一份」第 4 条）。
    for said in super::lite::from_cli(shell, &env, replace, given.then_some(&*program), words)? {
        say(&said);
    }
    let (done, said) = super::old::install(shell, &path, &program, &env, words)?;
    let shown = path.display().to_string();
    let values = [("path", shown.as_str()), ("shell", shell.name())];
    match done {
        Done::Installed => println!("{}", fill(&words.installed, &values)),
        Done::Updated => println!("{}", fill(&words.updated, &values)),
        Done::Foreign => {}
    }
    for said in said {
        say(&said);
    }
    if done == Done::Foreign {
        return Err(io::Error::other(fill(&words.foreign, &values)));
    }
    warn_policy(shell, words);
    Ok(())
}

/// 清旧版那一份、停用 LiteMiyu 那一份的一句（蓝图「旧版那一份」第 6 条）：清掉的同「已装」印到标准输出，出错、提醒的
/// 印到标准错误。
fn say(said: &super::old::Said) {
    if said.trouble {
        eprintln!("{}", said.text);
    } else {
        println!("{}", said.text);
    }
}

/// PowerShell 的执行策略不让跑启动文件（Windows 客户端默认 `Restricted`）：装了也不生效，说一声怎么改。不替人改：是安全设置。
fn warn_policy(shell: Shell, words: &Words) {
    if let Some(policy) = blocking_policy(shell) {
        eprintln!("{}", fill(&words.ps_policy, &[("policy", &policy)]));
    }
}

/// 这种 PowerShell 现在的执行策略不让跑启动文件的，交回它的名字；别的 shell、问不出、让跑的是 `None`。
pub fn blocking_policy(shell: Shell) -> Option<String> {
    if !shell.powershell() {
        return None;
    }
    let out = std::process::Command::new(shell.name())
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "Get-ExecutionPolicy",
        ])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    let policy = String::from_utf8_lossy(&out.stdout).trim().to_string();
    matches!(policy.as_str(), "Restricted" | "AllSigned").then_some(policy)
}

/// 从 `shell` 里删掉。
///
/// # Errors
///
/// 读写文件失败。
pub fn uninstall(shell: Shell, words: &Words) -> io::Result<()> {
    let env = |name: &str| std::env::var(name).ok();
    let path = shell.target(&env).ok_or_else(no_home)?;
    let shown = path.display().to_string();
    let values = [("path", shown.as_str()), ("shell", shell.name())];
    if uninstall_at(shell, &path)? {
        println!("{}", fill(&words.removed, &values));
    } else {
        println!("{}", fill(&words.not_installed, &values));
    }
    Ok(())
}

/// 三种 shell 各装没装，一行一种；旧版的那一份也在的说一声（只说不删，蓝图「旧版那一份」第 7 条）。
///
/// # Errors
///
/// 读文件失败（不在的不算）。
pub fn status(words: &Words) -> io::Result<()> {
    let env = |name: &str| std::env::var(name).ok();
    status_to(
        &shells::ALL,
        &env,
        words,
        &mut io::stdout(),
        &mut io::stderr(),
    )
}

/// [`status`] 的做法：看 `shells` 这几种，`env` 读环境变量，装没装印到 `out`，提醒印到 `err`。
///
/// # Errors
///
/// 读文件失败（不在的不算）、写不出去。
pub fn status_to(
    shells: &[Shell],
    env: &impl Fn(&str) -> Option<String>,
    words: &Words,
    out: &mut impl io::Write,
    err: &mut impl io::Write,
) -> io::Result<()> {
    for &shell in shells {
        let Some(path) = shell.target(env) else {
            continue;
        };
        let shown = path.display().to_string();
        let mut values = vec![("path", shown.as_str()), ("shell", shell.name())];
        let found = found(shell, &path)?;
        let line = match found {
            Found::Missing => fill(&words.status_missing, &values),
            Found::Foreign => fill(&words.status_foreign, &values),
            Found::Ours(Some(program)) if !program.is_file() => {
                let program = program.display().to_string();
                values.push(("program", &program));
                fill(&words.status_stale, &values)
            }
            Found::Ours(_) => fill(&words.status_installed, &values),
        };
        writeln!(out, "{line}")?;
        for said in super::old::warnings(shell, env, words) {
            writeln!(err, "{said}")?;
        }
    }
    Ok(())
}

/// 默认调哪个程序：核心转交 `miyu shellhook …` 时设的 `MIYU_PROGRAM`（主程序解开链接以后的真实位置，核心
/// `miyu-cli` 的 `packages.rs`；设计 60 系统源分包以后终端在 `/usr/share/miyu/packages/tui/bin/`，旁边没有 `miyu`，排期
/// 第 47 条），没有的照这个程序旁边的 `miyu`（随 Miyu 装的界面放在它旁边，设计 32 第六节），再没有的调自己。PATH 上有
/// 指着同一个文件的，记 PATH 上那个（[`on_path`]）：真实位置带版本号（Homebrew 的 `Cellar/miyu-core/<版本>/…`）、在
/// `/usr/lib/miyu/` 里，升级就断。
///
/// # Errors
///
/// 认不出自己在哪。
pub fn default_program() -> io::Result<PathBuf> {
    Ok(pick_program(
        std::env::var_os("MIYU_PROGRAM").map(PathBuf::from),
        &std::env::current_exe()?,
        std::env::var_os("PATH").as_deref(),
    ))
}

/// [`default_program`] 的挑法：`given` 是 `MIYU_PROGRAM`（空的、不是文件的不算），`me` 是这个程序。
pub(super) fn pick_program(
    given: Option<PathBuf>,
    me: &Path,
    path: Option<&std::ffi::OsStr>,
) -> PathBuf {
    let beside = me.with_file_name(if cfg!(windows) { "miyu.exe" } else { "miyu" });
    let program = given
        .filter(|p| p.is_file())
        .or_else(|| beside.is_file().then_some(beside))
        .unwrap_or_else(|| me.to_path_buf());
    on_path(&program, path).unwrap_or(program)
}

/// PATH（`path`）上同名、指着同一个文件的另一个路径。认自己在哪会解开链接（Linux 读 `/proc/self/exe`）：Homebrew 这类
/// 把程序放在带版本号的目录里（`Cellar/miyu/<版本>/bin/miyu`）、在 `bin` 里放链接的，记真路径的升级、清掉旧版以后
/// 装进去的那一行就不起作用了，链接还在。只认同一个文件：PATH 上别的 `miyu`（并行期的旧版，设计 27）不算。它自己就在
/// PATH 上的照旧（Arch 的 `/bin` 是 `/usr/bin` 的链接，不换成 `/bin/miyu`）。
pub(super) fn on_path(program: &Path, path: Option<&std::ffi::OsStr>) -> Option<PathBuf> {
    let real = fs::canonicalize(program).ok()?;
    let name = program.file_name()?;
    let found: Vec<PathBuf> = std::env::split_paths(path?)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(name))
        .collect();
    if found.iter().any(|f| f == program) {
        return None;
    }
    found
        .into_iter()
        .find(|f| fs::canonicalize(f).is_ok_and(|f| f == real))
}

/// 装进去的那一段。
pub fn block(shell: Shell, program: &Path) -> String {
    let p = shell.quote(program);
    let note = "# `miyu shellhook install` 写的，`miyu shellhook uninstall` 删";
    match shell {
        Shell::Fish => format!(
            "{MARK}\n{note}\nif status is-interactive; and test -x {p}\n    {p} shellhook script --shell fish --program {p} | source\nend\n"
        ),
        Shell::Bash => format!(
            "{MARK}\n{note}\nif [[ $- == *i* ]] && [ -x {p} ]; then eval \"$({p} shellhook script --shell bash --program {p})\"; fi\n{END}\n"
        ),
        Shell::Zsh => format!(
            "{MARK}\n{note}\nif [[ -o interactive && -x {p} ]]; then eval \"$({p} shellhook script --shell zsh --program {p})\"; fi\n{END}\n"
        ),
        // Windows PowerShell 5.1 照系统代码页读没有 BOM 的启动文件：这一段只写 ASCII 的说明。程序印的脚本照 UTF-8 读进来
        // （它照 `[Console]::OutputEncoding` 解码程序的输出，默认是系统代码页）。
        Shell::Pwsh | Shell::WinPs => {
            let name = shell.name();
            format!(
                "{MARK}\n# Written by `miyu shellhook install`; `miyu shellhook uninstall` removes it.\n\
                 if ([Environment]::UserInteractive -and (Test-Path -LiteralPath {p})) {{\n\
                 \x20   $__miyu_encoding = [Console]::OutputEncoding\n\
                 \x20   try {{ [Console]::OutputEncoding = [Text.UTF8Encoding]::new($false); $__miyu_script = (& {p} shellhook script --shell {name} --program {p}) -join \"`n\" }} finally {{ [Console]::OutputEncoding = $__miyu_encoding }}\n\
                 \x20   if ($__miyu_script) {{ Invoke-Expression $__miyu_script }}\n\
                 \x20   Remove-Variable __miyu_encoding, __miyu_script -ErrorAction Ignore\n\
                 }}\n{END}\n"
            )
        }
    }
}

/// 装进 `path`。
///
/// # Errors
///
/// 读写失败。
pub fn install_at(shell: Shell, path: &Path, program: &Path) -> io::Result<Done> {
    put(shell, path, program, read(path)?)
}

/// 装进 `path`，`existing` 当作它现在的内容（不在的是 `None`）：清旧版那一份的拿去掉旧段以后的，和装新的同一次写。
///
/// # Errors
///
/// 写失败。
pub(super) fn put(
    shell: Shell,
    path: &Path,
    program: &Path,
    existing: Option<Vec<u8>>,
) -> io::Result<Done> {
    let block = block(shell, program);
    let (text, done) = match (shell, existing) {
        (Shell::Fish, None) => (block.into_bytes(), Done::Installed),
        // 新建的 PowerShell 启动文件带 BOM：Windows PowerShell 5.1 才照 UTF-8 读（程序的路径里可能有中文）。
        (Shell::Pwsh | Shell::WinPs, None) => {
            (format!("\u{feff}{block}").into_bytes(), Done::Installed)
        }
        (Shell::Fish, Some(old)) if old.starts_with(MARK.as_bytes()) => {
            (block.into_bytes(), Done::Updated)
        }
        (Shell::Fish, Some(_)) => return Ok(Done::Foreign),
        (_, None) => (block.into_bytes(), Done::Installed),
        (_, Some(old)) => match cut(&old) {
            Some((before, after)) => ([before, block.as_bytes(), after].concat(), Done::Updated),
            None => {
                let gap: &[u8] = if old.is_empty() || old.ends_with(b"\n") {
                    b""
                } else {
                    b"\n"
                };
                ([&old[..], gap, block.as_bytes()].concat(), Done::Installed)
            }
        },
    };
    write(path, &text)?;
    Ok(done)
}

/// 从 `path` 删掉：删了的回 `true`，本来就没有的回 `false`。fish 不是自己写的文件也算没有。
///
/// # Errors
///
/// 读写失败。
pub fn uninstall_at(shell: Shell, path: &Path) -> io::Result<bool> {
    let Some(old) = read(path)? else {
        return Ok(false);
    };
    match shell {
        Shell::Fish if old.starts_with(MARK.as_bytes()) => {
            fs::remove_file(path)?;
            Ok(true)
        }
        Shell::Fish => Ok(false),
        Shell::Bash | Shell::Zsh | Shell::Pwsh | Shell::WinPs => match cut(&old) {
            Some((before, after)) => {
                write(path, &[before, after].concat())?;
                Ok(true)
            }
            None => Ok(false),
        },
    }
}

/// `path` 里装的是什么样。
///
/// # Errors
///
/// 读失败（不在的不算）。
pub fn found(shell: Shell, path: &Path) -> io::Result<Found> {
    let Some(text) = read(path)? else {
        return Ok(Found::Missing);
    };
    let ours = match shell {
        Shell::Fish if text.starts_with(MARK.as_bytes()) => Some(&text[..]),
        Shell::Fish => return Ok(Found::Foreign),
        Shell::Bash | Shell::Zsh | Shell::Pwsh | Shell::WinPs => {
            cut(&text).map(|(before, _)| &text[before.len()..])
        }
    };
    // 只拿来读记的程序，不写回去：不是 UTF-8 的字照替换符读。
    Ok(match ours {
        Some(ours) => Found::Ours(program_in(&String::from_utf8_lossy(ours))),
        None => Found::Missing,
    })
}

/// 装进去的那一段里记的程序：`test -x`、`-x`、`-LiteralPath` 后面那个单引号包着的词。
fn program_in(block: &str) -> Option<PathBuf> {
    // fish 的单引号里 \' \\ 是转义；POSIX 的引号里写不了引号，写成 '\''；PowerShell 的写成 ''（[`Shell::quote`]）。
    let fish = block.contains("status is-interactive");
    let lead = if block.contains("-LiteralPath '") {
        "-LiteralPath '"
    } else {
        "-x '"
    };
    let powershell = lead.starts_with("-L");
    let quoted = &block[block.find(lead)? + lead.len()..];
    let mut out = String::new();
    let mut at = 0;
    while let Some(rest) = quoted.get(at..) {
        if powershell && rest.starts_with("''") {
            out.push('\'');
            at += 2;
        } else if fish && rest.starts_with('\\') {
            let c = rest[1..].chars().next()?;
            out.push(c);
            at += 1 + c.len_utf8();
        } else if !fish && !powershell && rest.starts_with("'\\''") {
            out.push('\'');
            at += "'\\''".len();
        } else if rest.starts_with('\'') {
            return Some(PathBuf::from(out));
        } else {
            let c = rest.chars().next()?;
            out.push(c);
            at += c.len_utf8();
        }
    }
    None
}

/// 启动文件里自己那一段切出来：前面的、后面的（不含那一段）。没有的是 `None`。照字节切：文件不是 UTF-8 的也一样。
fn cut(text: &[u8]) -> Option<(&[u8], &[u8])> {
    let (mark, end) = (MARK.as_bytes(), END.as_bytes());
    let start = (0..text.len()).find(|&i| {
        text[i..].starts_with(mark)
            && (i == 0 || text[i - 1] == b'\n' || &text[..i] == "\u{feff}".as_bytes())
    })?;
    let end_at = text[start..].windows(end.len()).position(|w| w == end)? + start + end.len();
    let end = if text.get(end_at) == Some(&b'\n') {
        end_at + 1
    } else {
        end_at
    };
    Some((&text[..start], &text[end..]))
}

/// 读一个文件（顺着符号链接）；不在的是 `None`。
pub(super) fn read(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// 写一个文件：顺着符号链接写到它指的那个，先写在旁边再换过去，权限照原来的。
pub(super) fn write(path: &Path, text: &[u8]) -> io::Result<()> {
    let target = real(path)?;
    if let Some(dir) = target.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut name = target.file_name().unwrap_or_default().to_os_string();
    name.push(".miyu-shellhook.tmp");
    let temp = target.with_file_name(name);
    fs::write(&temp, text)?;
    if let Ok(meta) = fs::metadata(&target) {
        fs::set_permissions(&temp, meta.permissions())?;
    }
    fs::rename(&temp, &target)
}

/// 符号链接指的那个文件（一层层跟到底，指着不在的文件也照它）；不是链接的照原样。
fn real(path: &Path) -> io::Result<PathBuf> {
    let mut path = path.to_path_buf();
    for _ in 0..40 {
        match fs::symlink_metadata(&path) {
            Ok(meta) if meta.file_type().is_symlink() => {
                let link = fs::read_link(&path)?;
                path = match path.parent() {
                    Some(dir) if link.is_relative() => dir.join(link),
                    _ => link,
                };
            }
            _ => return Ok(path),
        }
    }
    Err(io::Error::other(format!(
        "{}: too many symlinks",
        path.display()
    )))
}

pub fn no_home() -> io::Error {
    io::Error::other("HOME is not set")
}
