//! herdr 通知：伪终端真 TUI、假核心和上报程序，不发真的桌面通知。
#![cfg(unix)]
mod support;
use miyu_session::testkit::{Play, Script};
use std::{
    os::unix::fs::PermissionsExt,
    time::{Duration, Instant},
};
use support::Home;

#[test]
fn a_reply_reports_to_herdr_and_sends_one_desktop_notification() {
    let home = Home::new(Script::new([Play::Says("通知验收回答。")]));
    let bin = home.root().join("notify-bin");
    std::fs::create_dir_all(&bin).expect("测试目录");
    let log = home.root().join("reports.log");
    std::fs::write(&log, "").expect("测试日志");
    for name in ["herdr-test", "notify-send", "osascript"] {
        let file = bin.join(name);
        std::fs::write(
            &file,
            format!("#!/bin/sh\nprintf '%s\\n' '{name}' \"$*\" >> \"$HERDR_TEST_REPORTS\"\n"),
        )
        .expect("假命令");
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).expect("可执行");
    }
    // 自己的假命令在最前面，接着测具的假通知、放音程序（提示音别真响：`support::fake_notifiers`），再是原来的 `PATH`。
    let path = format!(
        "{}:{}:{}",
        bin.display(),
        support::fake_notifiers(home.root()).display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let binary = bin.join("herdr-test").display().to_string();
    let log_name = log.display().to_string();
    let mut tui = home.tui_with(
        "zh_CN.UTF-8",
        &[
            ("PATH", &path),
            ("HERDR_ENV", "1"),
            ("HERDR_PANE_ID", "p-test"),
            ("HERDR_BIN_PATH", &binary),
            ("HERDR_TEST_REPORTS", &log_name),
        ],
    );
    tui.wait_for("开放权限");
    tui.send(b"\x1b[O");
    tui.say("测试通知");
    tui.wait_for("通知验收回答。");
    let until = Instant::now() + Duration::from_secs(3);
    loop {
        tui.pump(Duration::from_millis(50));
        let reported = std::fs::read_to_string(&log).expect("上报日志");
        if reported.matches("--state idle").count() >= 2
            && (reported.contains("notify-send") || reported.contains("osascript"))
        {
            assert!(reported.contains("--state working"));
            assert!(
                reported
                    .lines()
                    .filter(|line| *line == "notify-send" || *line == "osascript")
                    .count()
                    == 1,
                "{reported}"
            );
            break;
        }
        assert!(Instant::now() < until, "{reported}");
    }
}

/// herdr 报不上去时不往终端写字（review B7，2026-10-11）：上报在后台线程里，原来失败了 `eprintln!`，写进的是全屏界面
/// 所在的终端，界面只重画变了的格子，那行字一直留着。
#[test]
fn a_failing_herdr_report_writes_nothing_on_the_screen() {
    let home = Home::new(Script::new([Play::Says("回答完了。")]));
    let missing = home.root().join("no-such-herdr").display().to_string();
    let mut tui = home.tui_with(
        "zh_CN.UTF-8",
        &[
            ("HERDR_ENV", "1"),
            ("HERDR_PANE_ID", "p-test"),
            ("HERDR_BIN_PATH", &missing),
        ],
    );
    tui.wait_for("开放权限");
    tui.say("你好");
    tui.wait_for("回答完了。");
    tui.pump(Duration::from_millis(500));
    assert!(
        !tui.lines().iter().any(|l| l.contains("herdr")),
        "{}",
        tui.lines().join("\n")
    );
}

/// 被信号结束的（herdr 关了、关机）不退还窗格，留着恢复命令给 herdr 重启时用（2026-11-02 项目主人；2026-11-28 接了信号以后
/// 照人退出办，退还了，2027-01-01 查出）。
#[test]
fn a_hangup_keeps_the_herdr_pane_for_the_restart() {
    let home = Home::new(Script::new([]));
    let log = home.work.join("reports.log");
    let herdr = home.work.join("herdr-test");
    let script = format!("#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\n", log.display());
    std::fs::write(&herdr, script).expect("假命令");
    std::fs::set_permissions(&herdr, std::fs::Permissions::from_mode(0o755)).expect("可执行");
    let binary = herdr.display().to_string();
    let env = [
        ("HERDR_ENV", "1"),
        ("HERDR_PANE_ID", "p-test"),
        ("HERDR_BIN_PATH", binary.as_str()),
    ];
    for (signal, released) in [(true, 0), (false, 1)] {
        let mut tui = home.tui_with("zh_CN.UTF-8", &env);
        tui.wait_for("开放权限");
        if signal {
            tui.signal(rustix::process::Signal::HUP);
        } else {
            tui.say("/exit");
        }
        assert!(tui.ended_within(Duration::from_secs(10)).is_some());
        let reported = std::fs::read_to_string(&log).expect("上报日志");
        assert_eq!(
            reported.matches("release-agent").count(),
            released,
            "{reported}"
        );
    }
}
