//! macOS 上经 Miyu.app 弹的通知（蓝图「系统通知」第 9 条）：伪终端里起真的界面，假的应用包放在测具的假程序目录里（设了
//! `MIYU_TUI_FAKES` 的界面只在那里找，在 Linux 上也走这一条），不发真的桌面通知。
#![cfg(unix)]
mod support;

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use miyu_session::testkit::{Play, Script};
use support::Home;

/// 放一个假的应用包：收到的那份 JSON 记进 `app.log`，再跑 `then`。
fn fake_app(home: &Home, then: &str) -> PathBuf {
    let dir = support::fake_notifiers(home.root());
    let contents = dir.join("Miyu.app").join("Contents");
    std::fs::create_dir_all(contents.join("MacOS")).expect("应用包");
    std::fs::write(
        contents.join("Info.plist"),
        "<plist><dict><key>MiyuNotify</key><integer>1</integer></dict></plist>",
    )
    .expect("Info.plist");
    let log = dir.join("app.log");
    let program = contents.join("MacOS").join("miyu-applet");
    let script = format!(
        "#!/bin/sh\n{{ printf '%s ' $$ \"$*\"; cat; echo; }} >> '{}'\n{then}\n",
        log.display()
    );
    std::fs::write(&program, script).expect("假程序");
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).expect("可执行");
    log
}

fn read(path: &std::path::Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

/// 退回的那几条（`osascript`，或者误走了 `notify-send` 的）。
fn popped_elsewhere(home: &Home) -> usize {
    read(&support::notify_log(home.root()))
        .lines()
        .filter(|l| l.starts_with("osascript") || l.starts_with("notify-send"))
        .count()
}

/// 全屏：终端不在前台时答完，经应用包弹一条，不再走 `osascript`。
#[test]
fn a_reply_goes_through_the_app_once() {
    let home = Home::new(Script::new([Play::Says("答完了。")]));
    let log = fake_app(&home, "echo shown");
    let mut tui = home.tui_with(
        "zh_CN.UTF-8",
        &[("__CFBundleIdentifier", "com.apple.Terminal")],
    );
    tui.wait_for("开放权限");
    tui.send(b"\x1b[O");
    tui.say("在吗");
    tui.wait_for("答完了。");
    let until = Instant::now() + Duration::from_secs(10);
    while read(&log).is_empty() {
        assert!(Instant::now() < until, "没有经应用包弹");
        tui.pump(Duration::from_millis(50));
    }
    tui.pump(Duration::from_millis(500));
    let said = read(&log);
    assert_eq!(said.lines().count(), 1, "{said}");
    assert!(
        said.contains(" --notify {\"v\":1,")
            && said.contains("回答完了")
            && said.contains("\"activate\":\"com.apple.Terminal\""),
        "{said}"
    );
    assert_eq!(popped_elsewhere(&home), 0, "同一条只弹一遍");
}

/// shell 里说一句：答完进程马上退出，通知也不丢——应用包弹不了的，退出以前退回 `osascript`。
#[test]
fn a_notice_survives_shellhook_exiting_right_away() {
    for (then, elsewhere) in [("echo shown", 0), ("sleep 1\nexit 1", 1)] {
        let home = Home::new(Script::new([Play::Late {
            ms: 1500,
            text: "答完了。",
        }]));
        let log = fake_app(&home, then);
        let input = home.root().join("said");
        std::fs::write(&input, "在吗").expect("写得进去");
        let input = input.display().to_string();
        let mut hook =
            home.tui_args_with("zh_CN.UTF-8", &["shellhook", "say", "--input", &input], &[]);
        hook.pump(Duration::from_millis(500));
        hook.send(b"\x1b[O");
        hook.wait_for("答完了。");
        let end = Instant::now() + Duration::from_secs(20);
        while !hook.exited() {
            assert!(Instant::now() < end, "等不到收工");
            hook.pump(Duration::from_millis(50));
        }
        let said = read(&log);
        assert_eq!(said.lines().count(), 1, "{then}：{said}");
        assert_eq!(popped_elsewhere(&home), elsewhere, "{then}");
    }
}

/// 弹出来以后还在等人点的程序在自己的进程组里：关掉终端窗口、界面没了，它还在。关窗的测具只有 Linux 上有。
#[cfg(target_os = "linux")]
#[test]
fn a_helper_waiting_for_a_click_outlives_the_closed_window() {
    use rustix::process::{Pid, Signal, getpgid, kill_process, test_kill_process};
    let home = Home::new(Script::new([Play::Says("答完了。")]));
    let log = fake_app(&home, "echo shown\nexec sleep 60");
    let mut tui = home.tui("zh_CN.UTF-8");
    tui.wait_for("开放权限");
    tui.send(b"\x1b[O");
    tui.say("在吗");
    tui.wait_for("答完了。");
    let until = Instant::now() + Duration::from_secs(10);
    while !read(&log).ends_with('\n') {
        assert!(Instant::now() < until, "没有经应用包弹");
        tui.pump(Duration::from_millis(50));
    }
    tui.pump(Duration::from_millis(500));
    let said = read(&log);
    let raw: i32 = said.split(' ').next().unwrap().parse().expect("进程号");
    let helper = Pid::from_raw(raw).unwrap();
    let group = getpgid(Some(helper)).expect("还活着");
    let own = tui.pid().and_then(|pid| Pid::from_raw(pid as i32));
    let ours = getpgid(own).expect("界面的进程组");
    tui.hang_up();
    let gone = tui.gone_within(Duration::from_secs(10));
    std::thread::sleep(Duration::from_millis(300));
    let alive = test_kill_process(helper).is_ok();
    // 先清掉它再断言：断言失败也不留着。
    if alive {
        kill_process(helper, Signal::KILL).expect("清掉假程序");
    }
    assert!(gone, "关了窗口界面要退出");
    assert_eq!(group, helper, "在自己的进程组里");
    assert_ne!(group, ours);
    assert!(alive, "界面退出以后它还在等人点");
    assert_eq!(popped_elsewhere(&home), 0);
}
