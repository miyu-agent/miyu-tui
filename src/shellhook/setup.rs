//! 给终端界面的第一次引导用（2026-10-23 项目主人：引导里加一步「是否无缝集成至终端」）：这台机器上有哪几种 shell、
//! 装没装，装、删。同一个程序里直接调，不走命令行、不走核心；装、删照 `shellhook install`、`uninstall` 那一套，只是
//! 不往标准输出印，结果交回去由界面画。

use std::path::PathBuf;

use super::install::{self, Done, Found};
use super::lite;
use super::shells::{self, Shell};
use super::words::{Words, fill};

/// 一种 shell。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// 名字：`fish`、`bash`、`zsh`，装、删时照它认。
    pub name: &'static str,
    /// 已经装好了（自己写的那一段在；记的程序不在了的也算装了，再装一次换成现在的）。
    pub installed: bool,
    /// LiteMiyu 的那一份也在（蓝图「LiteMiyu 那一份」第 5 条）：界面给「替换并安装」（字表 `lite_choice`），选它调
    /// [`replace`]。
    pub litemiyu: bool,
}

/// 这台机器上有的 shell：PATH 上找得到的，和找不到却已经装过的（删得掉）。照 `status` 的先后。
pub fn shells() -> Vec<Entry> {
    let env = |name: &str| std::env::var(name).ok();
    let path = std::env::var_os("PATH");
    shells::ALL
        .into_iter()
        .filter_map(|shell| {
            let installed = shell
                .target(&env)
                .and_then(|target| install::found(shell, &target).ok())
                .is_some_and(|found| matches!(found, Found::Ours(_)));
            (installed || on_path(shell.name(), path.as_deref())).then_some(Entry {
                name: shell.name(),
                installed,
                litemiyu: lite::present(shell, &env),
            })
        })
        .collect()
}

/// 装进 `name` 这种 shell，调这个程序旁边的 `miyu`（同 `shellhook install` 不带 `--program`）。旧版那一份同样先备份
/// 再删（蓝图「旧版那一份」），清了哪几处、出了什么错的话交回来，一处一行，由界面显示。LiteMiyu 的那一份也在、它的程序
/// 还在的不装（蓝图「LiteMiyu 那一份」第 5 条），交回的话说选「替换并安装」（[`replace`]）。
///
/// # Errors
///
/// 认不出的名字、没有家目录、读写失败、fish 那个文件不是自己写的、PowerShell 的执行策略不让加载（这时已经装上了）、
/// LiteMiyu 的那一份还在：交回给人看的话，那一句在前，清旧版那一份的几行跟在后面（一行一句）。
pub fn install(name: &str) -> Result<Vec<String>, String> {
    install_with(name, false)
}

/// 「替换并安装」：同 [`install`](fn@install)，LiteMiyu 的那一份不问，先停用再装（同 `shellhook install --replace`）。
///
/// # Errors
///
/// 同 [`install`](fn@install)；停用不成的不装，交回原因。
pub fn replace(name: &str) -> Result<Vec<String>, String> {
    install_with(name, true)
}

fn install_with(name: &str, replace: bool) -> Result<Vec<String>, String> {
    let words = Words::detect().map_err(|e| e.to_string())?;
    let program = install::default_program().map_err(|e| e.to_string())?;
    let env = |key: &str| std::env::var(key).ok();
    let litemiyu = lite::on_path(std::env::var_os("PATH").as_deref());
    install_in(name, &env, &program, (replace, litemiyu), &words)
}

/// [`install`](fn@install) 的做法：`env` 读环境变量，调 `program`；`replace` 是选了「替换并安装」，`litemiyu` 是 PATH 上的
/// LiteMiyu 程序（不在的是 `None`）。
pub(super) fn install_in(
    name: &str,
    env: &impl Fn(&str) -> Option<String>,
    program: &std::path::Path,
    (replace, litemiyu): (bool, Option<PathBuf>),
    words: &Words,
) -> Result<Vec<String>, String> {
    let (shell, target) = locate(name, env, words)?;
    let ask = lite::Ask {
        replace,
        program: litemiyu,
        given: None,
        mode: lite::Mode::Setup,
    };
    let retired = match lite::settle(shell, env, ask, words).map_err(|e| e.to_string())? {
        lite::Settled::Go(said) => said,
        lite::Settled::Stop(text) => return Err(text),
    };
    let (done, said) =
        super::old::install(shell, &target, program, env, words).map_err(|e| e.to_string())?;
    let lines: Vec<String> = retired
        .into_iter()
        .chain(said)
        .map(|said| said.text)
        .collect();
    // 失败的那一句在前，清旧版那一份的几行跟在后面，界面不丢。
    let failed = |error: String| {
        Err(std::iter::once(error)
            .chain(lines.clone())
            .collect::<Vec<_>>()
            .join("\n"))
    };
    match done {
        // 装上了，可 PowerShell 的执行策略不让加载启动文件：照失败说，告诉人怎么改（不替人改安全设置）。
        Done::Installed | Done::Updated => match install::blocking_policy(shell) {
            Some(policy) => failed(fill(&words.ps_policy, &[("policy", &policy)])),
            None => Ok(lines),
        },
        Done::Foreign => {
            let shown = target.display().to_string();
            failed(fill(
                &words.foreign,
                &[("path", shown.as_str()), ("shell", shell.name())],
            ))
        }
    }
}

/// 从 `name` 这种 shell 里删掉；本来就没装的也算成了。
///
/// # Errors
///
/// 认不出的名字、没有家目录、读写失败：交回给人看的一句。
pub fn uninstall(name: &str) -> Result<(), String> {
    let words = Words::detect().map_err(|e| e.to_string())?;
    let env = |key: &str| std::env::var(key).ok();
    let (shell, target) = locate(name, &env, &words)?;
    install::uninstall_at(shell, &target)
        .map(drop)
        .map_err(|e| e.to_string())
}

/// 名字认成 shell、找到装在哪。
fn locate(
    name: &str,
    env: &impl Fn(&str) -> Option<String>,
    words: &Words,
) -> Result<(Shell, PathBuf), String> {
    let shell = Shell::named(name).ok_or_else(|| fill(&words.unknown_shell, &[("shell", name)]))?;
    let target = shell
        .target(env)
        .ok_or_else(|| install::no_home().to_string())?;
    Ok((shell, target))
}

/// PATH 上有没有叫这个名字的程序（Windows 上照 `.exe` 找）。
fn on_path(name: &str, path: Option<&std::ffi::OsStr>) -> bool {
    let file = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    };
    path.is_some_and(|path| std::env::split_paths(path).any(|dir| dir.join(&file).is_file()))
}

#[cfg(test)]
mod tests {
    use super::on_path;

    #[test]
    fn a_shell_counts_only_when_it_is_on_the_path() {
        let dir = std::env::temp_dir().join(format!("miyu-shellhook-setup-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = if cfg!(windows) { "zsh.exe" } else { "zsh" };
        std::fs::write(dir.join(file), b"").unwrap();
        assert!(on_path("zsh", Some(dir.as_os_str())));
        assert!(!on_path("fish", Some(dir.as_os_str())));
        assert!(!on_path("zsh", None));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
