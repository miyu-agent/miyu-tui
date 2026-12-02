//! 伪终端里的端到端测试：复制先写系统剪贴板（蓝图 `tui.md`「鼠标复制的验收」，2026-12-02 主人在 Mac 上报：选中的字没进
//! 剪贴板，粘出来还是旧的——原来只发 OSC 52，macOS 自带的「终端」不认）。系统剪贴板是测具放的假命令（Linux 有 Wayland 的
//! `wl-copy`，macOS 的 `pbcopy`，`support/fakes.rs`），收到的字记进日志；写成了就不再发 OSC 52。
#![cfg(unix)]

mod support;

use std::time::{Duration, Instant};

use miyu_session::testkit::{Play, Script};
use support::Home;
use unicode_width::UnicodeWidthStr;

#[test]
fn a_mouse_selection_goes_to_the_system_clipboard_without_osc52() {
    let home = Home::new(Script::new([Play::Says("收到。")]));
    // Linux 上有 Wayland 才写 `wl-copy`（假的）；macOS 照 `pbcopy`（测具起的界面不在进程里写，假的）。
    let mut tui = home.tui_with("zh_CN.UTF-8", &[("WAYLAND_DISPLAY", "miyu-test")]);
    tui.wait_for("开放权限");
    let full = (1..=12)
        .map(|n| format!("原文第 {n} 行"))
        .collect::<Vec<_>>()
        .join("\n");
    tui.send(format!("\x1b[200~{full}\x1b[201~").as_bytes());
    tui.wait_for("[已粘贴 12 行]");
    let (x, y) = tui
        .lines()
        .iter()
        .enumerate()
        .find_map(|(row, line)| {
            let at = line.find("[已粘贴 12 行]")?;
            Some((line[..at].width() + 1, row + 1))
        })
        .expect("屏幕上有块");
    tui.record();
    let end = usize::from(support::COLS) - 1;
    tui.send(format!("\x1b[<0;{x};{y}M\x1b[<32;{end};{y}M\x1b[<0;{end};{y}m").as_bytes());
    tui.wait_for("已复制");
    let log = support::clipboard_log(home.root());
    let deadline = Instant::now() + support::WAIT;
    while std::fs::read_to_string(&log).unwrap_or_default() != full {
        assert!(
            Instant::now() < deadline,
            "系统剪贴板收到原文：{:?}",
            std::fs::read_to_string(&log)
        );
        tui.pump(Duration::from_millis(50));
    }
    tui.pump(Duration::from_millis(100));
    let bytes = tui.recorded();
    assert!(
        !bytes.windows(5).any(|w| w == b"\x1b]52;"),
        "系统剪贴板写成了：不再发 OSC 52"
    );
}
