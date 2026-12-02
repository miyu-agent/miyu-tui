//! `shellhook remove` 和 `shellhook uninstall` 一样删掉装进去的那一段（蓝图 `shellhook.md`「命令」，2026-12-02 主人要）。
//! 家目录指到临时目录，不碰真的启动文件；不接终端跑（标准输入接空）。
#![cfg(unix)]

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};

const MARK: &str = "# >>> miyu shellhook >>>";
const BEFORE: &str = "export A=1\n";

/// 一个测试一个临时目录：`h/` 是家目录（`.bashrc` 在这），`miyu` 是装进去调的程序。
struct Sandbox(PathBuf);

impl Sandbox {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("miyu-remove-{name}-{}", std::process::id()));
        drop(fs::remove_dir_all(&root));
        fs::create_dir_all(root.join("h")).expect("临时目录里读写得了");
        let root = fs::canonicalize(&root).expect("临时目录里读写得了");
        fs::write(root.join("miyu"), b"").expect("临时目录里读写得了");
        fs::write(root.join("h/.bashrc"), BEFORE).expect("临时目录里读写得了");
        Self(root)
    }

    fn rc(&self) -> String {
        fs::read_to_string(self.0.join("h/.bashrc")).expect("临时目录里读写得了")
    }

    /// 跑 `miyu-tui shellhook <args>`：交回退出码、标准输出、标准错误。
    fn run(&self, args: &[&str]) -> (Option<i32>, String, String) {
        let out = Command::new(env!("CARGO_BIN_EXE_miyu-tui"))
            .arg("shellhook")
            .args(args)
            .env("HOME", self.0.join("h"))
            .env("XDG_CONFIG_HOME", self.0.join("h/.config"))
            .env("MIYU_HOME", self.0.join("miyu-home"))
            .env("PATH", self.0.join("bin"))
            .env("LANG", "zh_CN.UTF-8")
            .env_remove("LC_ALL")
            .env_remove("LC_MESSAGES")
            .env_remove("ZDOTDIR")
            .env_remove("MIYU_PROGRAM")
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

#[test]
fn remove_takes_the_hook_out_like_uninstall() {
    let sandbox = Sandbox::new("bash");
    let program = sandbox.0.join("miyu").display().to_string();
    let (code, out, err) = sandbox.run(&["install", "--shell", "bash", "--program", &program]);
    assert_eq!(code, Some(0), "{out}{err}");
    assert!(sandbox.rc().contains(MARK), "{}", sandbox.rc());
    let (code, out, err) = sandbox.run(&["remove", "--shell", "bash"]);
    assert_eq!(code, Some(0), "{out}{err}");
    assert_eq!(sandbox.rc(), BEFORE, "装进去的那一段删掉了，别的原样");
}

#[test]
fn the_help_names_remove() {
    let sandbox = Sandbox::new("help");
    let (code, out, _) = sandbox.run(&["--help"]);
    assert_eq!(code, Some(0));
    assert!(
        out.lines()
            .any(|l| l.trim_start().starts_with("remove [--shell")),
        "{out}"
    );
    assert!(out.contains("same as uninstall"), "{out}");
}
