//! 伪终端里的端到端测试：窗口窄了，框下面那一行的累计比供应商名先收，上下文的环留到最后（蓝图 `tui.md`「框下面那一行」；
//! 2026-12-01 主人：「总消耗应该比供应商更先隐藏」）。

mod support;

use std::time::Duration;

use miyu_session::testkit::{Play, Script};
use support::Home;

/// 剧本的模型和端点：底栏写「deepseek-v4 deepseek」，供应商名收掉以后只剩「deepseek-v4」。
const WITH_PROVIDER: &str = "deepseek-v4 deepseek";

#[test]
fn a_narrow_footer_drops_the_total_before_the_provider_name() {
    let script = Script::new([Play::Says("answer-one"), Play::Holds]);
    let home = Home::with_settings(script, "");
    let mut tui = home.tui("zh_CN.UTF-8");
    tui.wait_for("开放权限");
    tui.say("topic-one");
    tui.wait_for("answer-one");
    // 剧本报的用量一共 110，命中 40：累计写 `110(C36%)` 这样，前面是环。
    tui.wait_for("110(C");
    let footer = |lines: Vec<String>| {
        lines
            .into_iter()
            .rfind(|l| l.contains("deepseek-v4"))
            .unwrap_or_default()
    };
    let mut provider_without_total = false;
    for cols in (24..=60).rev().step_by(2) {
        tui.resize(30, cols);
        tui.pump(Duration::from_millis(250));
        let row = footer(tui.lines());
        let total = row.contains("110(C");
        let provider = row.contains(WITH_PROVIDER);
        assert!(
            !total || provider,
            "{cols} 列：累计还在、供应商名先收了：{row:?}"
        );
        provider_without_total |= provider && !total;
    }
    assert!(
        provider_without_total,
        "窄到一定程度应该只收累计、留着供应商名"
    );
}
