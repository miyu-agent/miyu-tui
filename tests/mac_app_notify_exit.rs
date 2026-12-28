//! 退出时还有通知没交完（蓝图「系统通知」第 9 条）：等的时候人已经回到 shell 了，敲的字一个不少地留给 shell；被信号结束的不等，
//! 已经还原的终端不再写第二遍。假的 Miyu.app 故意慢（`mac_app_notify.rs` 同一套办法，在 Linux 上也走这一条）。只在 Linux 上跑：
//! 要看终端还原了没有（测具的 `cooked`）。
#![cfg(target_os = "linux")]
mod support;

use std::os::unix::fs::PermissionsExt;
use std::time::{Duration, Instant};

use miyu_session::testkit::{Play, Script};
use support::{Home, Tui};

/// 离开备用屏的那一句：还原一次写一遍。
const LEAVE: &[u8] = b"\x1b[?1049l";
/// 界面退了以后 shell 接着读两行、印出来。
const THEN_READ: &str = "read a; read b; echo \"got<$a><$b>\"";

/// 核心，加一个 4 秒以后才说交到了的假应用包。
fn home() -> Home {
    let home = Home::new(Script::new([Play::Late {
        ms: 1500,
        text: "答完了。",
    }]));
    let contents = support::fake_notifiers(home.root())
        .join("Miyu.app")
        .join("Contents");
    let program = contents.join("MacOS").join("miyu-applet");
    std::fs::create_dir_all(contents.join("MacOS")).expect("应用包");
    let plist = "<plist><dict><key>MiyuNotify</key><integer>1</integer></dict></plist>";
    std::fs::write(contents.join("Info.plist"), plist).expect("Info.plist");
    let script = "#!/bin/sh\ncat > /dev/null\nsleep 4\necho shown\n";
    std::fs::write(&program, script).expect("假程序");
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).expect("可执行");
    home
}

/// 终端不在前台时说一句、等答完：通知在交了。
fn answered(tui: &mut Tui) {
    tui.wait_for("开放权限");
    tui.send(b"\x1b[O");
    tui.say("在吗");
    tui.wait_for("答完了。");
    tui.pump(Duration::from_millis(300));
}

/// 等终端还原：界面已经收拾完，在等通知。
fn restored(tui: &mut Tui) {
    let end = Instant::now() + Duration::from_secs(5);
    while !tui.cooked() {
        assert!(Instant::now() < end, "终端没还原");
        tui.pump(Duration::from_millis(10));
    }
    tui.pump(Duration::from_millis(200));
}

/// 敲两行，都归 shell。
fn both_lines_reach_the_shell(tui: &mut Tui) {
    restored(tui);
    tui.send(b"one\r");
    tui.pump(Duration::from_millis(200));
    tui.send(b"two\r");
    tui.pump(Duration::from_millis(200));
    assert!(!tui.shows("got<"), "还在等通知的时候敲的才算");
    tui.wait_for("got<one><two>");
}

#[test]
fn lines_typed_while_the_full_screen_waits_reach_the_shell() {
    let home = home();
    let line = format!("'{}'; {THEN_READ}", env!("CARGO_BIN_EXE_miyu-tui"));
    let mut tui = home.tui_via("zh_CN.UTF-8", "/bin/sh", &["-c", &line]);
    answered(&mut tui);
    tui.say("/exit");
    both_lines_reach_the_shell(&mut tui);
}

#[test]
fn lines_typed_while_shellhook_waits_reach_the_shell() {
    let home = home();
    let input = home.root().join("said");
    std::fs::write(&input, "在吗").expect("写得进去");
    let line = format!(
        "'{}' shellhook say --input '{}'; {THEN_READ}",
        env!("CARGO_BIN_EXE_miyu-tui"),
        input.display()
    );
    let mut tui = home.tui_via("zh_CN.UTF-8", "/bin/sh", &["-c", &line]);
    tui.pump(Duration::from_millis(500));
    tui.send(b"\x1b[O");
    tui.wait_for("答完了。");
    both_lines_reach_the_shell(&mut tui);
}

fn restores(recorded: &[u8]) -> usize {
    recorded
        .windows(LEAVE.len())
        .filter(|w| *w == LEAVE)
        .count()
}

/// 收到信号退的不等通知；等通知的时候按 `Ctrl+C` 当场结束。两种都只还原一遍终端。
#[test]
fn a_signal_does_not_wait_and_the_terminal_is_restored_once() {
    for exit_first in [false, true] {
        let home = home();
        let mut tui = home.tui("zh_CN.UTF-8");
        answered(&mut tui);
        tui.record();
        if exit_first {
            tui.say("/exit");
            restored(&mut tui);
            tui.send(b"\x03");
        } else {
            tui.signal(rustix::process::Signal::TERM);
        }
        let how = tui.ended_within(Duration::from_secs(3));
        assert!(
            matches!(how, Some(Some(_))),
            "照信号结束、不等通知（{exit_first}）：{how:?}"
        );
        tui.pump(Duration::from_millis(100));
        assert_eq!(restores(&tui.recorded()), 1, "先退出的：{exit_first}");
    }
}
