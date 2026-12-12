//! 伪终端里的端到端测试：新会话默认不再自动弹出人格和预设框（蓝图 `tui.md`「新会话：人格、工作区」第 1 条），起来不闪选择框；
//! 默认预设不可用而弹出预设框时，按 `Ctrl+C` / `Ctrl+D` 照常退出。

mod support;

use std::time::Duration;

use miyu_session::testkit::Script;
use support::Home;

#[test]
fn new_session_uses_defaults_without_flashing_pick_box() {
    let home = Home::new(Script::new([]));
    // 两回：第一回没有记下的样子，第二回照记下的先画（`look.rs`）。
    for round in 0..2 {
        // 测具默认替人选好人格、预设；这里清掉，走真的新会话那一套。
        let mut tui = home.tui_with(
            "zh_CN.UTF-8",
            &[("MIYU_TUI_PERSONA", ""), ("MIYU_TUI_PRESET", "")],
        );
        let start = tui.record_from_here();
        tui.wait_for("开放权限");
        tui.pump(Duration::from_millis(800));
        let recorded = tui.recorded();
        for frame in support::frames(start, &recorded) {
            assert!(
                !frame
                    .iter()
                    .any(|l| l.contains("请选择人格") || l.contains("请选择预设")),
                "第 {round} 回有一帧画了选择框：\n{}",
                frame.join("\n")
            );
        }
        assert!(tui.shows("Tab 切换权限级别"), "{}", tui.lines().join("\n"));
    }
}

#[test]
fn ctrl_c_and_ctrl_d_quit_from_the_pick_box_that_replaces_the_input() {
    // 2026-10-23 项目主人：「这个界面我期望能 ctrl+C/Ctrl+D 退出 tui」。
    let home = Home::with_settings(Script::new([]), "[preset]\ndefault = \"nope\"\n");
    for key in [b"\x03", b"\x04"] {
        // 默认预设不可用，清掉测具环境变量后开头弹出预设框。
        let mut tui = home.tui_with("zh_CN.UTF-8", &[("MIYU_TUI_PRESET", "")]);
        tui.wait_for("请选择预设");
        tui.key(key);
        assert!(tui.exited(), "{key:?} 没退出：\n{}", tui.lines().join("\n"));
    }
}
