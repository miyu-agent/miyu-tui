//! 蓝图「LiteMiyu 那一份」的测试：家目录、`ZDOTDIR`、`XDG_CONFIG_HOME` 都经 `env` 指到临时目录（先 canonicalize：macOS 的
//! `/var` 是链接），不碰真的启动文件；LiteMiyu 的程序用测试自己写的假脚本，路径直接给，不去 PATH 上找。

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::super::setup::install_in;
use super::super::shells::Shell;
use super::super::words::Words;
use super::{Ask, END, MARK, Mode, Settled, on_path, settle};

/// 一个测试一个临时的家目录，用完删掉。
struct Home {
    root: PathBuf,
    zdotdir: bool,
}

impl Home {
    fn new(name: &str) -> Self {
        let root =
            std::env::temp_dir().join(format!("miyu-lite-hook-{name}-{}", std::process::id()));
        drop(fs::remove_dir_all(&root));
        fs::create_dir_all(&root).unwrap();
        let root = fs::canonicalize(&root).unwrap();
        Self {
            root,
            zdotdir: false,
        }
    }

    /// `ZDOTDIR` 设成家目录下的 `zdot`。
    fn with_zdotdir(mut self) -> Self {
        fs::create_dir_all(self.root.join("zdot")).unwrap();
        self.zdotdir = true;
        self
    }

    fn at(&self, rel: &str) -> PathBuf {
        self.root.join(rel)
    }

    fn env(&self) -> impl Fn(&str) -> Option<String> + '_ {
        move |name: &str| match name {
            "HOME" => Some(self.root.display().to_string()),
            "XDG_CONFIG_HOME" => Some(self.root.join(".config").display().to_string()),
            "ZDOTDIR" if self.zdotdir => Some(self.root.join("zdot").display().to_string()),
            _ => None,
        }
    }

    /// 照 `ask` 办 `shell` 的 LiteMiyu 那一份。
    fn settle(&self, shell: Shell, ask: Ask<'_>) -> Settled {
        settle(shell, &self.env(), ask, &words()).unwrap()
    }

    /// 家目录下名字里带 `litemiyu-hook` 的（备份），相对路径。
    fn backups(&self) -> Vec<String> {
        let mut found = Vec::new();
        let mut dirs = vec![self.root.clone()];
        while let Some(dir) = dirs.pop() {
            for entry in fs::read_dir(&dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    dirs.push(path.clone());
                }
                let rel = path.strip_prefix(&self.root).unwrap().display().to_string();
                if rel.contains("litemiyu-hook") {
                    found.push(rel.replace('\\', "/"));
                }
            }
        }
        found.sort();
        found
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.root));
    }
}

fn words() -> Words {
    Words::of("zh").unwrap()
}

/// LiteMiyu 写进 bash、zsh 启动文件的那一段（照它的 `install.rs` 的 `block`）。
fn lite(shell: &str) -> String {
    format!(
        "{MARK}\n# 由 `litemiyu shellhook install` 写入，用 `litemiyu shellhook uninstall` 移除\nif [[ $- == *i* ]] && [ -x '/usr/bin/litemiyu' ]; then eval \"$('/usr/bin/litemiyu' shellhook script --shell {shell} --program '/usr/bin/litemiyu')\"; fi\n{END}\n"
    )
}

/// 那一段前后的字节：带不是 UTF-8 的字节、`\r\n`，最后一行没有换行。
const BEFORE: &[u8] = b"export A=1\r\n# \xff\xfe not utf-8\n";
const AFTER: &[u8] = b"alias ll='ls -l'\n\xe4\xbd\xa0\xe5\xa5\xbd no newline";

/// 一份带 LiteMiyu 那一段的启动文件。
fn rc_with_lite(shell: &str) -> Vec<u8> {
    [BEFORE, lite(shell).as_bytes(), AFTER].concat()
}

/// 不会被调到的程序（不问、不印命令时才调）。
fn never() -> Option<PathBuf> {
    Some(PathBuf::from("/nonexistent/litemiyu"))
}

fn go(settled: Settled) -> Vec<String> {
    match settled {
        Settled::Go(said) => said.into_iter().map(|said| said.text).collect(),
        Settled::Stop(text) => panic!("该停用再装，却停了：{text}"),
    }
}

fn stop(settled: Settled) -> String {
    match settled {
        Settled::Stop(text) => text,
        Settled::Go(said) => panic!("该不装，却往下装了：{said:?}"),
    }
}

/// 回答 `reply`，记下问了什么。
fn answering<'a>(
    reply: &'a str,
    asked: &'a mut Vec<String>,
) -> impl FnMut(&str) -> io::Result<String> + 'a {
    move |question: &str| {
        asked.push(question.to_string());
        Ok(reply.to_string())
    }
}

#[test]
fn nothing_found_goes_ahead_without_asking() {
    let home = Home::new("none");
    fs::write(home.at(".bashrc"), b"export A=1\n").unwrap();
    let mut asked = Vec::new();
    let mut answer = answering("n", &mut asked);
    let ask = Ask {
        replace: false,
        program: never(),
        given: None,
        mode: Mode::Ask(&mut answer),
    };
    assert!(go(home.settle(Shell::Bash, ask)).is_empty());
    drop(answer);
    assert!(asked.is_empty(), "没有 LiteMiyu 那一份的不问");
}

#[test]
fn answering_no_in_a_terminal_installs_nothing_and_leaves_the_file_alone() {
    let home = Home::new("no");
    let rc = home.at(".bashrc");
    fs::write(&rc, rc_with_lite("bash")).unwrap();
    let mut asked = Vec::new();
    let mut answer = answering("n\n", &mut asked);
    let ask = Ask {
        replace: false,
        program: never(),
        given: None,
        mode: Mode::Ask(&mut answer),
    };
    let text = stop(home.settle(Shell::Bash, ask));
    drop(answer);
    assert_eq!(asked.len(), 1, "问了一次");
    assert!(asked[0].contains(&rc.display().to_string()) && asked[0].contains("[y/N]"));
    assert!(asked[0].contains("第 3–6 行"), "说清在第几行：{}", asked[0]);
    assert!(
        text.contains("没有安装") && text.contains("miyu shellhook install --shell bash --replace")
    );
    assert_eq!(
        fs::read(&rc).unwrap(),
        rc_with_lite("bash"),
        "答 n 一个字节都不动"
    );
    assert!(home.backups().is_empty());
}

#[test]
fn not_a_terminal_prints_commands_that_can_be_copied() {
    let home = Home::new("script");
    let zsh = Home::new("script-zsh").with_zdotdir();
    fs::write(home.at(".bashrc"), rc_with_lite("bash")).unwrap();
    let ask = Ask {
        replace: false,
        program: never(),
        given: Some(Path::new("/opt/my miyu/miyu")),
        mode: Mode::Script,
    };
    let text = stop(home.settle(Shell::Bash, ask));
    for line in [
        "  litemiyu shellhook uninstall --shell bash\n",
        "  miyu shellhook install --shell bash --program '/opt/my miyu/miyu'\n",
        "  miyu shellhook install --shell bash --program '/opt/my miyu/miyu' --replace",
    ] {
        assert!(text.contains(line), "少了「{line}」：\n{text}");
    }
    assert_eq!(fs::read(home.at(".bashrc")).unwrap(), rc_with_lite("bash"));
    // zsh 认 `ZDOTDIR` 下的那个。
    fs::write(zsh.at("zdot/.zshrc"), rc_with_lite("zsh")).unwrap();
    let ask = Ask {
        replace: false,
        program: never(),
        given: None,
        mode: Mode::Script,
    };
    let text = stop(zsh.settle(Shell::Zsh, ask));
    assert!(
        text.contains("  miyu shellhook install --shell zsh --replace"),
        "{text}"
    );
    assert!(text.contains(&zsh.at("zdot/.zshrc").display().to_string()));
}

#[test]
fn a_missing_litemiyu_program_means_cut_it_out_without_asking() {
    for (shell, rel, zdot) in [
        (Shell::Bash, ".bashrc", false),
        (Shell::Zsh, "zdot/.zshrc", true),
    ] {
        let home = Home::new(&format!("gone-{}", shell.name()));
        let home = if zdot { home.with_zdotdir() } else { home };
        let rc = home.at(rel);
        fs::write(&rc, rc_with_lite(shell.name())).unwrap();
        let ask = Ask {
            replace: false,
            program: None,
            given: None,
            // 脚本里调也一样：程序不在的不问、不印命令。
            mode: Mode::Script,
        };
        let said = go(home.settle(shell, ask));
        let bak = PathBuf::from(format!("{}.litemiyu-hook.bak", rc.display()));
        assert_eq!(
            fs::read(&rc).unwrap(),
            [BEFORE, AFTER].concat(),
            "{rel}：只去掉那一段，前后的字节一个不动"
        );
        assert_eq!(
            fs::read(&bak).unwrap(),
            rc_with_lite(shell.name()),
            "原文件整份备份"
        );
        assert!(said[0].contains("找不到 LiteMiyu 的程序"), "{said:?}");
        let shown = rc.display().to_string();
        assert!(
            said.iter().any(|l| l.contains(&shown)
                && l.contains("3–6")
                && l.contains(&bak.display().to_string())),
            "说清动了哪个文件、哪几行、备份在哪：{said:?}"
        );
    }
}

#[test]
fn fish_is_known_by_its_first_line_and_renamed_out_of_the_way() {
    let home = Home::new("fish");
    let dir = home.at(".config/fish/conf.d");
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("litemiyu-shellhook.fish");
    let body = format!("{MARK}\nif status is-interactive\nend\n");
    fs::write(&file, &body).unwrap();
    let ask = Ask {
        replace: true,
        program: None,
        given: None,
        mode: Mode::Script,
    };
    let said = go(home.settle(Shell::Fish, ask));
    let moved = dir.join("litemiyu-shellhook.fish.litemiyu-hook.bak");
    assert!(!file.exists(), "fish 不再读它");
    assert_eq!(fs::read_to_string(&moved).unwrap(), body, "东西还在，原样");
    assert!(
        said.iter()
            .any(|l| l.contains(&moved.display().to_string())),
        "{said:?}"
    );
    // 第一行不是它的记号的不认、不碰。
    fs::write(&file, "# someone else\n").unwrap();
    let ask = Ask {
        replace: false,
        program: never(),
        given: None,
        mode: Mode::Script,
    };
    assert!(go(home.settle(Shell::Fish, ask)).is_empty());
    assert_eq!(fs::read_to_string(&file).unwrap(), "# someone else\n");
}

#[test]
fn a_block_without_its_end_is_never_cut_and_nothing_is_installed() {
    let home = Home::new("unclosed");
    let rc = home.at(".bashrc");
    let text = format!("a\n{MARK}\nb\n");
    fs::write(&rc, &text).unwrap();
    let ask = Ask {
        replace: true,
        program: None,
        given: None,
        mode: Mode::Script,
    };
    let said = stop(home.settle(Shell::Bash, ask));
    assert!(
        said.contains("第 2 行") && said.contains("没有结尾"),
        "{said}"
    );
    assert_eq!(fs::read_to_string(&rc).unwrap(), text);
    assert!(home.backups().is_empty());
}

#[test]
fn litemiyu_is_found_on_the_path_only_as_a_file() {
    let home = Home::new("path");
    let bin = home.at("bin");
    fs::create_dir_all(&bin).unwrap();
    let joined = std::env::join_paths([home.at("empty"), bin.clone()]).unwrap();
    assert_eq!(on_path(Some(&joined)), None);
    let name = if cfg!(windows) {
        "litemiyu.exe"
    } else {
        "litemiyu"
    };
    fs::write(bin.join(name), b"").unwrap();
    assert_eq!(on_path(Some(&joined)), Some(bin.join(name)));
    assert_eq!(on_path(None), None);
}

#[test]
fn setup_offers_replace_and_install_and_replace_does_it() {
    let home = Home::new("setup");
    let rc = home.at(".bashrc");
    fs::write(&rc, rc_with_lite("bash")).unwrap();
    let program = Path::new("/x/miyu");
    let refused = install_in("bash", &home.env(), program, (false, never()), &words()).unwrap_err();
    assert!(
        refused.contains("替换并安装") && refused.contains("3–6"),
        "{refused}"
    );
    assert_eq!(fs::read(&rc).unwrap(), rc_with_lite("bash"), "没选的不动");
    // 选了「替换并安装」：程序不在的直接停用，装上 Miyu 的。
    let lines = install_in("bash", &home.env(), program, (true, None), &words()).unwrap();
    let now = fs::read(&rc).unwrap();
    assert!(now.starts_with(&[BEFORE, AFTER].concat()), "前后的字节不动");
    assert!(String::from_utf8_lossy(&now).contains("# >>> miyu shellhook >>>"));
    assert!(
        lines.iter().any(|l| l.contains("litemiyu-hook.bak")),
        "{lines:?}"
    );
}

#[cfg(unix)]
mod program;
