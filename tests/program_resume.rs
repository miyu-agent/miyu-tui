//! 伪终端里的端到端测试：照 Program Resume Protocol（OSC 7577）把恢复命令写给终端（蓝图 `tui.md`「系统通知」第 11 条，issue #545）。
#![cfg(unix)]

mod support;

use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use miyu_session::testkit::{Play, Script};
use rustix::process::Signal;
use sha2::{Digest, Sha256};
use support::{Home, Tui};

const TOKEN: &str = "test-token-0123456789abcdef";

/// 起界面，恢复命令的程序（`miyu-tui`）放进 `PATH`；`token` 是终端给的令牌。
fn open(home: &Home, token: Option<&str>) -> Tui {
    let mut tui = start(home, token, &[]);
    tui.wait_for("开放权限");
    tui
}

/// 同 [`open`]，带参数 `args`，不等它连上。
fn start(home: &Home, token: Option<&str>, args: &[&str]) -> Tui {
    let bin = home.work.join("bin");
    std::fs::create_dir_all(&bin).expect("建得了目录");
    let own = bin.join("miyu-tui");
    if !own.exists() {
        std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_miyu-tui"), own).expect("链得过去");
    }
    let path = format!(
        "{}:{}:{}",
        bin.display(),
        support::fake_notifiers(home.root()).display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let mut env = vec![("PATH", path.as_str())];
    env.extend(token.map(|token| ("OSC7577_TOKEN", token)));
    let mut tui = home.tui_args_with("zh_CN.UTF-8", args, &env);
    tui.record();
    tui
}

/// 一句里写的动作：验过签名、进程号，`argv` 拆回原来的字。
fn action(body: &str, pid: u32) -> String {
    let (signed, mac) = body.rsplit_once(":mac=").expect("签了名");
    let want: String = Sha256::digest(format!("{signed}:{TOKEN}"))
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(mac, want, "签名对不上：{body}");
    let fields: Vec<&str> = signed.split(':').collect();
    assert_eq!(fields[0], format!("pid={pid}"));
    match fields[2].strip_prefix("argv=") {
        Some(argv) => argv
            .split(',')
            .map(|word| String::from_utf8(STANDARD.decode(word).expect("是 base64")).expect("是字"))
            .collect::<Vec<_>>()
            .join(" "),
        None => fields[2].to_string(),
    }
}

/// 从上一次看到现在写过的每一句的动作。一句可能分两次读到：停一下收齐再看。
fn actions(tui: &mut Tui, pid: u32) -> Vec<String> {
    tui.pump(Duration::from_millis(100));
    let wrote = tui.recorded();
    tui.record();
    String::from_utf8_lossy(&wrote)
        .split("\x1b]7577;")
        .skip(1)
        .map(|rest| action(rest.split('\x1b').next().unwrap_or_default(), pid))
        .collect()
}

/// 等到写来下一句。
fn next(tui: &mut Tui, pid: u32) -> String {
    let end = Instant::now() + support::WAIT;
    loop {
        tui.pump(Duration::from_millis(50));
        let mut wrote = actions(tui, pid);
        if let Some(last) = wrote.pop() {
            assert!(wrote.is_empty(), "一次写了好几句：{wrote:?}、{last}");
            return last;
        }
        assert!(Instant::now() < end, "等不到下一句");
    }
}

#[test]
fn each_session_replaces_it_and_a_new_or_finished_one_clears_it() {
    let home = Home::new(Script::new([Play::Says("一。"), Play::Says("二。")]));
    let mut tui = open(&home, Some(TOKEN));
    let pid = tui.pid().expect("有进程号");
    assert!(actions(&mut tui, pid).is_empty(), "首页还没有会话，不写");
    tui.say("第一个");
    let first = next(&mut tui, pid);
    let id = first
        .strip_prefix("miyu-tui --resume ")
        .expect("带会话编号");
    assert_eq!(id.len(), 36, "完整的编号：{first}");
    tui.wait_for("一。");
    tui.say("/new");
    assert_eq!(next(&mut tui, pid), "clear=1");
    tui.say("第二个");
    let second = next(&mut tui, pid);
    assert!(second.starts_with("miyu-tui --resume ") && second != first);
    tui.wait_for("二。");
    tui.say("/exit");
    assert_eq!(next(&mut tui, pid), "clear=1", "人退出的清掉");
}

#[test]
fn a_signal_leaves_it_for_the_terminal_to_come_back_to() {
    let home = Home::new(Script::new([Play::Says("好。")]));
    let mut tui = open(&home, Some(TOKEN));
    let pid = tui.pid().expect("有进程号");
    tui.say("你好");
    let said = next(&mut tui, pid);
    let id = said.rsplit(' ').next().expect("带会话编号");
    tui.wait_for("好。");
    tui.signal(Signal::HUP);
    assert!(tui.ended_within(Duration::from_secs(10)).is_some());
    tui.pump(Duration::from_millis(300));
    assert!(actions(&mut tui, pid).is_empty(), "被信号结束的不清");

    // 照它回来：报的还是这一个；接上以后开新的照样清（2027-01-01 在真的 herdr-core 里查出没清）。
    let mut back = start(&home, Some(TOKEN), &["--resume", id]);
    let pid = back.pid().expect("有进程号");
    assert_eq!(next(&mut back, pid), said);
    back.wait_for("好。");
    back.say("/new");
    assert_eq!(next(&mut back, pid), "clear=1");
}

#[test]
fn a_resumed_session_is_known_before_the_core_answers() {
    let home = Home::new(Script::new([]));
    home.stop_core();
    let id = "00000000-0000-7000-8000-000000000001";
    let mut tui = start(&home, Some(TOKEN), &["--resume", id]);
    let pid = tui.pid().expect("有进程号");
    assert_eq!(next(&mut tui, pid), format!("miyu-tui --resume {id}"));
    tui.pump(Duration::from_secs(1));
    assert!(actions(&mut tui, pid).is_empty(), "还没连上，不清");
}

#[test]
fn a_terminal_without_a_token_gets_nothing() {
    let home = Home::new(Script::new([Play::Says("好。")]));
    let mut tui = open(&home, None);
    tui.say("你好");
    tui.wait_for("好。");
    tui.pump(Duration::from_millis(500));
    let wrote = tui.recorded();
    assert!(!wrote.windows(4).any(|bytes| bytes == b"7577"));
}

#[test]
fn an_editor_does_not_get_the_token() {
    let home = Home::new(Script::new([]));
    let seen = home.work.join("seen");
    let editor = format!("sh -c 'echo \"[$OSC7577_TOKEN]\" > {}'", seen.display());
    let mut tui = home.tui_with(
        "zh_CN.UTF-8",
        &[
            ("VISUAL", &editor),
            ("EDITOR", &editor),
            ("OSC7577_TOKEN", TOKEN),
        ],
    );
    tui.wait_for("开放权限");
    tui.key(b"\x07");
    let end = Instant::now() + support::WAIT;
    while !seen.exists() && Instant::now() < end {
        tui.pump(Duration::from_millis(100));
    }
    tui.pump(Duration::from_millis(200));
    assert_eq!(std::fs::read_to_string(&seen).expect("编辑器跑过"), "[]\n");
}
