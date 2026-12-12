//! 伪终端里的端到端测试：新会话开头的预设框读不读得出来（蓝图 `tui.md`「新会话：人格、工作区」第 1 条）。2026-12-02 主人报：
//! 开着托盘第一次打开终端界面，一直停在「请选择预设 · 正在加载…」，退出重进就好了。这几条照「终端界面没等到」的几种样子摆：
//! 核心晚一点才起来、核心刚连上就卡住（请求停在路上）再断掉重连。都读得出来：终端界面断线时忘掉在途的请求、重连读到配置时
//! 再要一次两份列表（`app/new_session.rs` 的 `picks_configured`）。
#![cfg(unix)]

mod support;

use std::time::Duration;

use miyu_session::testkit::Script;
use support::Home;

/// 不带测具的预设：开头弹预设框（出厂没有人格，人格框不弹）。
const ASK: [(&str, &str); 1] = [("MIYU_TUI_PRESET", "")];

#[test]
fn the_preset_box_loads_when_the_core_comes_up_after_the_view() {
    let home = Home::with_settings(Script::new([]), "[preset]\ndefault = \"nope\"\n");
    home.stop_core();
    let mut tui = home.tui_with("zh_CN.UTF-8", &ASK);
    tui.pump(Duration::from_millis(1500));
    home.restart_core();
    tui.wait_for("全部功能");
}

#[test]
fn the_preset_box_loads_after_the_core_hung_while_the_view_connected() {
    let home = Home::with_settings(Script::new([]), "[preset]\ndefault = \"nope\"\n");
    home.freeze_core();
    let mut tui = home.tui_with("zh_CN.UTF-8", &ASK);
    tui.pump(Duration::from_millis(1500));
    home.stop_core();
    tui.pump(Duration::from_millis(300));
    home.restart_core();
    tui.wait_for("全部功能");
}

#[test]
fn the_preset_box_loads_after_its_first_request_was_lost() {
    // 起来以后不同的时刻卡住核心：两份列表的请求有的发了没回、有的还没发，接着断线、重连。
    for wait in [30, 150, 400] {
        let home = Home::with_settings(Script::new([]), "[preset]\ndefault = \"nope\"\n");
        let mut tui = home.tui_with("zh_CN.UTF-8", &ASK);
        tui.pump(Duration::from_millis(wait));
        home.freeze_core();
        tui.pump(Duration::from_millis(400));
        home.stop_core();
        tui.pump(Duration::from_millis(200));
        home.restart_core();
        tui.wait_for("全部功能");
    }
}
