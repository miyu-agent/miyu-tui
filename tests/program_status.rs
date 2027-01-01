//! 伪终端里的端到端测试：照 Program Status Protocol（OSC 7501）把状态写给终端（蓝图 `tui.md`「系统通知」第 10 条，issue #545）。
#![cfg(unix)]

mod support;

use std::time::{Duration, Instant};

use miyu_kernel::event::ErrorClass;
use miyu_kernel::tool::Access;
use miyu_session::testkit::{Play, Script};
use miyu_tool::testkit::{Act, Fake};
use rustix::process::Signal;
use support::{Home, Tui};

const IDLE: &str = "state=idle:app=miyu";
const WORKING: &str = "state=working:app=miyu";

/// 起界面，从一开始就录。
fn open(home: &Home, env: &[(&str, &str)]) -> Tui {
    let mut tui = home.tui_with("zh_CN.UTF-8", env);
    tui.record();
    tui.wait_for("开放权限");
    tui
}

/// 到现在写过的每一句，照先后。
fn states(seen: &mut Vec<u8>, tui: &mut Tui) -> Vec<String> {
    seen.extend(tui.recorded());
    tui.record();
    let text = String::from_utf8_lossy(seen).into_owned();
    text.split("\x1b]7501;")
        .skip(1)
        .map(|rest| rest.split('\x1b').next().unwrap_or_default().to_string())
        .collect()
}

/// 等到写过的正好是 `want`。
fn wait_states(tui: &mut Tui, want: &[&str]) {
    let mut seen = Vec::new();
    let end = Instant::now() + support::WAIT;
    loop {
        tui.pump(Duration::from_millis(50));
        let wrote = states(&mut seen, tui);
        if wrote == want {
            break;
        }
        assert!(Instant::now() < end, "写过的是 {wrote:#?}，要 {want:#?}");
    }
    assert!(
        !tui.lines().iter().any(|line| line.contains("7501")),
        "屏幕上印出来了：\n{}",
        tui.lines().join("\n")
    );
}

#[test]
fn a_turn_works_then_rests_and_leaving_clears_it() {
    let home = Home::new(Script::new([Play::Says("好。")]));
    let mut tui = open(&home, &[]);
    wait_states(&mut tui, &[IDLE]);
    tui.say("你好");
    wait_states(&mut tui, &[WORKING, IDLE]);
    tui.say("/exit");
    wait_states(&mut tui, &["state=clear"]);
}

#[test]
fn a_question_and_an_approval_say_which_one_they_wait_for() {
    let ask = serde_json::json!({"questions": [
        {"header": "语言", "question": "用哪种语言写？", "options": [{"label": "Rust"}, {"label": "Python"}]}
    ]});
    let script = Script::new([
        Play::Calls(vec![("ask_user".into(), ask.to_string())]),
        Play::Calls(vec![(
            miyu_tool::PACKAGE.into(),
            r#"{"install": "kit"}"#.into(),
        )]),
        Play::Says("装好了。"),
    ]);
    let installer = Fake::new(miyu_tool::PACKAGE, Access::Install, Act::Echo);
    let home = Home::with_installer(script, "", installer);
    let mut tui = open(&home, &[]);
    tui.say("装一下");
    tui.wait_for("用哪种语言写？");
    wait_states(
        &mut tui,
        &[IDLE, WORKING, "state=blocked:kind=question:app=miyu"],
    );
    tui.key(b"\r");
    tui.wait_for("允许本次");
    wait_states(
        &mut tui,
        &[WORKING, "state=blocked:kind=permission:app=miyu"],
    );
    tui.key(b"\r");
    wait_states(&mut tui, &[WORKING, IDLE]);
}

#[test]
fn a_failed_turn_is_an_error_until_the_next_one() {
    let home = Home::new(Script::new([
        Play::Fails {
            class: ErrorClass::Auth,
            wait_ms: None,
        },
        Play::Says("好了。"),
    ]));
    let mut tui = open(&home, &[]);
    tui.say("你好");
    wait_states(&mut tui, &[IDLE, WORKING, "state=error:app=miyu"]);
    tui.say("再来");
    wait_states(&mut tui, &[WORKING, IDLE]);
}

#[test]
fn the_status_follows_the_session_on_screen() {
    let home = Home::new(Script::new([Play::Holds]));
    let mut tui = open(&home, &[]);
    tui.say("慢慢来");
    wait_states(&mut tui, &[IDLE, WORKING]);
    tui.say("/new");
    wait_states(&mut tui, &[IDLE]);
    // 那个会话还在做：切回去又是在做。
    tui.say("/resume");
    tui.wait_for("1 个");
    tui.key(b"\r");
    wait_states(&mut tui, &[WORKING]);
}

/// 看着子代理的会话时，它停下了不是主会话停下了（2027-01-01 审查查出：原来照正在看的这一个报，写成空闲，回来也不改）。
#[test]
fn an_agent_on_screen_does_not_speak_for_the_main_session() {
    let args = serde_json::json!({"description": "查资料", "prompt": "去查一下"});
    let script = Script::new([
        Play::Calls(vec![("subagent".into(), args.to_string())]),
        Play::Holds,
        Play::Holds,
    ]);
    let home = Home::with_tools(script, "");
    let mut tui = open(&home, &[]);
    tui.say("派个子代理");
    tui.wait_for("● 主会话");
    tui.wait_for("○ 查资料");
    wait_states(&mut tui, &[IDLE, WORKING]);
    tui.key(b"\x1b[B");
    tui.key(b"\x1b[B");
    tui.key(b"\r");
    tui.wait_for("● 查资料");
    tui.key(b"x");
    tui.wait_for("已停止");
    tui.pump(Duration::from_millis(500));
    let wrote = states(&mut Vec::new(), &mut tui);
    assert!(wrote.is_empty(), "主会话还在做，不改：{wrote:?}");
}

#[test]
fn a_signal_clears_it_too() {
    let home = Home::new(Script::new([Play::Holds]));
    let mut tui = open(&home, &[]);
    tui.say("慢慢来");
    wait_states(&mut tui, &[IDLE, WORKING]);
    tui.signal(Signal::TERM);
    wait_states(&mut tui, &["state=clear"]);
}

#[test]
fn an_editor_borrows_the_terminal_without_clearing_it() {
    let home = Home::new(Script::new([Play::Holds]));
    let mut tui = open(&home, &[("VISUAL", "true"), ("EDITOR", "true")]);
    tui.say("慢慢来");
    wait_states(&mut tui, &[IDLE, WORKING]);
    tui.key(b"\x07");
    wait_states(&mut tui, &[WORKING]);
}
