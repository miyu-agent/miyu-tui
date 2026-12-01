//! `shellhook install` 遇到 LiteMiyu 的那一份（蓝图 `shellhook.md`「LiteMiyu 那一份」）：真程序在伪终端里问、答 y 换掉、
//! 答 n 不动；不接终端的不装、印命令；`--replace` 不问。家目录、PATH 都指到临时目录，不碰真的启动文件；LiteMiyu 的程序是
//! 测试写的假脚本。
#![cfg(unix)]

mod support;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use support::Tui;

const MARK: &str = "# >>> litemiyu shellhook >>>";
const END: &str = "# <<< litemiyu shellhook <<<";
const BEFORE: &str = "export A=1\n";
const AFTER: &str = "alias ll='ls -l'\n";

/// 一个测试一个临时目录：`h/` 是家目录（`.bashrc` 在这），`bin/` 放假的 `litemiyu`，`miyu` 是装进去调的程序。
struct Sandbox(PathBuf);

impl Sandbox {
    fn new(name: &str) -> Self {
        let root =
            std::env::temp_dir().join(format!("miyu-lite-pty-{name}-{}", std::process::id()));
        drop(fs::remove_dir_all(&root));
        fs::create_dir_all(root.join("h")).expect("临时目录里读写得了");
        fs::create_dir_all(root.join("bin")).expect("临时目录里读写得了");
        let root = fs::canonicalize(&root).expect("临时目录里读写得了");
        fs::write(root.join("miyu"), b"").expect("临时目录里读写得了");
        let rc = format!("{BEFORE}{MARK}\nif true; then :; fi\n{END}\n{AFTER}");
        fs::write(root.join("h/.bashrc"), rc).expect("临时目录里读写得了");
        Self(root)
    }

    fn rc(&self) -> String {
        fs::read_to_string(self.0.join("h/.bashrc")).expect("临时目录里读写得了")
    }

    fn untouched(&self) -> bool {
        self.rc() == format!("{BEFORE}{MARK}\nif true; then :; fi\n{END}\n{AFTER}")
    }

    /// 换成了 Miyu 的：LiteMiyu 那一段没了，前后的原样，Miyu 那一段接在后面。
    fn replaced(&self) -> bool {
        let rc = self.rc();
        rc.starts_with(&format!("{BEFORE}{AFTER}"))
            && rc.contains("# >>> miyu shellhook >>>")
            && !rc.contains(MARK)
    }

    /// 在 `bin/` 里写一个假的 `litemiyu`：被调时把那一段去掉（拷回去掉以后的样子）。
    fn fake_litemiyu(&self) {
        use std::os::unix::fs::PermissionsExt;
        let clean = self.0.join("clean");
        fs::write(&clean, format!("{BEFORE}{AFTER}")).expect("临时目录里读写得了");
        let path = self.0.join("bin/litemiyu");
        let script = format!(
            "#!/bin/sh\n[ \"$1\" = probe ] && exit 0\n/bin/cp '{}' \"$HOME/.bashrc\"\n",
            clean.display()
        );
        fs::write(&path, script).expect("临时目录里读写得了");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("临时目录里读写得了");
        // 别的测试线程正在起子进程时，刚写完的脚本可能还被继承的写句柄占着（ETXTBSY）：空跑到起得来为止。
        for _ in 0..200 {
            match Command::new(&path).arg("probe").status() {
                Ok(_) => return,
                Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy => {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                Err(e) => panic!("{e}"),
            }
        }
        panic!("假的 litemiyu 一直起不来");
    }

    /// PATH：只有 `bin/`（这台机器上真装着的 `litemiyu` 不算进来）。
    fn path(&self) -> String {
        self.0.join("bin").display().to_string()
    }

    fn args(&self) -> Vec<String> {
        let program = self.0.join("miyu").display().to_string();
        [
            "shellhook",
            "install",
            "--shell",
            "bash",
            "--program",
            &program,
        ]
        .map(String::from)
        .to_vec()
    }

    /// 在伪终端里跑 `shellhook install`（标准输入是终端）。
    fn in_terminal(&self) -> Tui {
        let home = self.0.join("h").display().to_string();
        let path = self.path();
        let args = self.args();
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        Tui::program(
            &self.0.join("miyu-home"),
            &self.0,
            "zh_CN.UTF-8",
            &[
                ("HOME", &home),
                ("PATH", &path),
                ("XDG_CONFIG_HOME", &format!("{home}/.config")),
            ],
            &args,
            env!("CARGO_BIN_EXE_miyu-tui"),
        )
    }

    /// 不接终端跑（标准输入接空）：交回退出码、标准输出、标准错误。
    fn in_script(&self, extra: &[&str]) -> (Option<i32>, String, String) {
        let out = Command::new(env!("CARGO_BIN_EXE_miyu-tui"))
            .args(self.args())
            .args(extra)
            .env("HOME", self.0.join("h"))
            .env("XDG_CONFIG_HOME", self.0.join("h/.config"))
            .env("MIYU_HOME", self.0.join("miyu-home"))
            .env("PATH", self.path())
            .env("LANG", "zh_CN.UTF-8")
            .env_remove("LC_ALL")
            .env_remove("LC_MESSAGES")
            .env_remove("ZDOTDIR")
            .stdin(Stdio::null())
            .output()
            .expect("起得来 miyu-tui");
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
        (out.status.code(), text(&out.stdout), text(&out.stderr))
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.0));
    }
}

fn backup_of(dir: &Path) -> PathBuf {
    dir.join("h/.bashrc.litemiyu-hook.bak")
}

#[test]
fn in_a_terminal_answering_yes_replaces_it() {
    let sandbox = Sandbox::new("yes");
    sandbox.fake_litemiyu();
    let mut tui = sandbox.in_terminal();
    tui.wait_for("是否替换成 Miyu 的？[y/N]");
    assert!(tui.shows("是 LiteMiyu 的终端集成"), "先说在哪发现的");
    tui.key(b"y\r");
    tui.wait_for("已装进");
    assert!(tui.exited());
    assert!(tui.shows("已运行 litemiyu shellhook uninstall --shell bash"));
    assert!(sandbox.replaced(), "换成了 Miyu 的：\n{}", sandbox.rc());
}

#[test]
fn in_a_terminal_answering_no_installs_nothing() {
    let sandbox = Sandbox::new("no");
    sandbox.fake_litemiyu();
    let mut tui = sandbox.in_terminal();
    tui.wait_for("[y/N]");
    tui.key(b"n\r");
    tui.wait_for("没有安装。要替换的话运行");
    assert!(tui.exited());
    // 那条命令长，折成了两行：接起来看。
    let screen = tui.lines().concat();
    assert!(screen.contains("--replace"), "{screen}");
    assert!(
        sandbox.untouched(),
        "答 n 一个字节都不动：\n{}",
        sandbox.rc()
    );
    assert!(!backup_of(&sandbox.0).exists());
}

#[test]
fn from_a_script_it_installs_nothing_and_prints_the_commands() {
    let sandbox = Sandbox::new("script");
    sandbox.fake_litemiyu();
    let (code, _, err) = sandbox.in_script(&[]);
    assert_eq!(code, Some(1), "{err}");
    assert!(
        err.contains("  litemiyu shellhook uninstall --shell bash\n"),
        "{err}"
    );
    assert!(err.contains("--replace"), "{err}");
    assert!(sandbox.untouched());
    // 照印的那条 `--replace` 跑：不问，换掉。
    let (code, out, err) = sandbox.in_script(&["--replace"]);
    assert_eq!(code, Some(0), "{out}{err}");
    assert!(sandbox.replaced(), "{}", sandbox.rc());
}

#[test]
fn without_the_litemiyu_program_it_is_cut_out_and_backed_up() {
    let sandbox = Sandbox::new("gone");
    let (code, out, err) = sandbox.in_script(&[]);
    assert_eq!(code, Some(0), "{out}{err}");
    assert!(
        out.contains("找不到 LiteMiyu 的程序") && out.contains("litemiyu-hook.bak"),
        "{out}"
    );
    assert!(sandbox.replaced(), "{}", sandbox.rc());
    let backup = fs::read_to_string(backup_of(&sandbox.0)).expect("临时目录里读写得了");
    assert!(backup.contains(MARK), "原文件整份备份");
}
