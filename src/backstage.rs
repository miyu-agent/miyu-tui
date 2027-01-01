//! 「软件后台」打开一个软件的后台页（蓝图「配置页」第 43c 条，核心 `package-pages.md`「终端」第 2 条）：在后台跑
//! `<核心程序> pkg page <编号> --print`，拿回它印的网址，交给系统的打开方式开（发版前 check 14：不靠网页，自己起服务的包直接
//! 是它自己的页）；不认 `pkg page` 的旧核心（用法错，退出码 2）再跑 `web --package <编号> --format json` 拿 `{url}`。核心程序照
//! `MIYU_CORE_BIN`，再照
//! 核心转交 `miyu tui` 时设的 `MIYU_PROGRAM`；都没有的不跑（不去 `PATH` 里找：装着旧版的机器上那是旧版，旧版不认的子命令
//! 会当成一句话发出去）。跑完照 `wake` 叫醒主循环（同 `service.rs`）。

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};

use crate::notify::Wake;

/// 跑完的：哪个包、名字，拿到的网址或者没跑成的那一句。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    /// 包的编号。
    pub id: String,
    /// 包的名字（状态行用）。
    pub name: String,
    /// 网址；没跑成的是标准错误的第一行（没有的是退出码、没起来的原因）。
    pub url: Result<String, String>,
}

/// 跑哪个核心程序：`MIYU_CORE_BIN`，再是 `MIYU_PROGRAM`；都没有的是 `None`。
pub fn program() -> Option<PathBuf> {
    core_bin().or_else(|| given("MIYU_PROGRAM"))
}

/// 人指明的核心程序（`MIYU_CORE_BIN`）。
pub fn core_bin() -> Option<PathBuf> {
    given("MIYU_CORE_BIN")
}

/// 环境变量 `name` 里写的程序，空的不算。
fn given(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|bin| !bin.is_empty())
        .map(|bin| crate::local::expand_home(bin, std::env::home_dir().as_deref()))
}

/// 旧核心不认 `pkg page`：用法错的退出码。
const USAGE: i32 = 2;

/// 读印出来的网址：`pkg page --print` 印的是一行网址，`web --format json` 印的是带 `url` 的一行；都没有的照标准错误的第一行说。
pub fn read(stdout: &str, stderr: &str, status: Option<i32>) -> Result<String, String> {
    let url = stdout.lines().rev().map(str::trim).find_map(|line| {
        if line.starts_with("http://") || line.starts_with("https://") {
            return Some(line.to_string());
        }
        let got: serde_json::Value = serde_json::from_str(line).ok()?;
        got["url"].as_str().map(str::to_string)
    });
    if let Some(url) = url.filter(|u| !u.is_empty()) {
        return Ok(url);
    }
    let first = stderr.lines().map(str::trim).find(|l| !l.is_empty());
    Err(match (first, status) {
        (Some(line), _) => line.to_string(),
        (None, Some(code)) => format!("exit {code}"),
        (None, None) => "killed".to_string(),
    })
}

/// 在跑的、跑完的。
pub struct Backstage {
    tx: Sender<Reply>,
    rx: Receiver<Reply>,
    /// 跑完叫醒主循环（`main.rs` 装上）。
    wake: Option<Wake>,
}

impl std::fmt::Debug for Backstage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Backstage").finish_non_exhaustive()
    }
}

impl Default for Backstage {
    fn default() -> Self {
        let (tx, rx) = channel();
        Self { tx, rx, wake: None }
    }
}

impl Backstage {
    /// 跑完怎么叫醒主循环。
    pub fn set_wake(&mut self, wake: Wake) {
        self.wake = Some(wake);
    }

    /// 在后台要这个包的后台页网址；不知道核心程序在哪的不跑（按键那里已经说过了）。
    pub fn open(&mut self, id: String, name: String) {
        let Some(program) = program() else {
            return;
        };
        let (tx, wake) = (self.tx.clone(), self.wake.clone());
        std::thread::spawn(move || {
            let run = |args: &[&str]| {
                std::process::Command::new(&program)
                    .args(args)
                    .stdin(std::process::Stdio::null())
                    .output()
            };
            let mut out = run(&["pkg", "page", &id, "--print"]);
            if out.as_ref().is_ok_and(|o| o.status.code() == Some(USAGE)) {
                out = run(&["web", "--package", &id, "--format", "json"]);
            }
            let url = match out {
                Ok(out) => read(
                    &String::from_utf8_lossy(&out.stdout),
                    &String::from_utf8_lossy(&out.stderr),
                    out.status.code(),
                ),
                Err(e) => Err(e.to_string()),
            };
            // 界面已经关了的，跑完也没人收。
            if tx.send(Reply { id, name, url }).is_ok()
                && let Some(wake) = wake
            {
                wake();
            }
        });
    }

    /// 收下跑完的。
    pub fn take(&mut self) -> Option<Reply> {
        self.rx.try_recv().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::read;

    #[test]
    fn the_url_comes_from_the_json_line_and_a_failure_from_stderr() {
        let ok = read(
            "{\"url\":\"http://127.0.0.1:8770/#package=x\",\"first\":false}\n",
            "",
            Some(0),
        );
        assert_eq!(ok, Ok("http://127.0.0.1:8770/#package=x".into()));
        let bad = read("", "\nminiweb: no such package\nmore\n", Some(2));
        assert_eq!(bad, Err("miniweb: no such package".into()));
        assert_eq!(read("", "", Some(3)), Err("exit 3".into()));
        assert_eq!(read("{\"url\":\"\"}", "", Some(0)), Err("exit 0".into()));
        // `pkg page --print` 印的是一行网址（发版前 check 14）。
        let page = read("http://127.0.0.1:18302/#miyu=abc\n", "", Some(0));
        assert_eq!(page, Ok("http://127.0.0.1:18302/#miyu=abc".into()));
        let missing = read("", "miyu: 软件包不存在\n", Some(1));
        assert_eq!(missing, Err("miyu: 软件包不存在".into()));
    }
}
