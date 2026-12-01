//! 伪终端里的端到端测试：窗口一点点变窄，框下面那一行照先后收（蓝图 `tui.md`「框下面那一行」；2026-12-01 主人：「如果窗口
//! 过窄，就按照现在litemiyu的逻辑缩略」）：累计 → 权限级别的字 → 供应商名 → 上下文。剧本没有价钱、没有界面块，模型编号
//! 只有一段，这几样这里看不到（单元测试 `ui::footer` 守着）。

mod support;

use std::time::Duration;

use miyu_session::testkit::{Play, Script};
use support::Home;

/// 剧本的模型和端点：底栏写「deepseek-v4 deepseek」，供应商名收掉以后只剩「deepseek-v4」。
const WITH_PROVIDER: &str = "deepseek-v4 deepseek";

/// 剧本报的用量一共 110，命中率 40%。
const TOTAL: &str = "Σ110(C40%)";

/// 剧本的模型没报窗口：上下文只写用了多少。
const CONTEXT: &str = "110";

/// 右边那一段的几格：最后一大段空白后面的，照 ` · ` 分开。
fn right_cells(row: &str) -> Vec<String> {
    row.trim_end()
        .rsplit("  ")
        .next()
        .unwrap_or_default()
        .split(" · ")
        .map(|c| c.trim().to_string())
        .collect()
}

#[test]
fn a_narrow_footer_drops_its_parts_in_order() {
    let script = Script::new([Play::Says("answer-one"), Play::Holds]);
    let home = Home::with_settings(script, "");
    let mut tui = home.tui("zh_CN.UTF-8");
    tui.wait_for("开放权限");
    tui.say("topic-one");
    tui.wait_for("answer-one");
    tui.wait_for(TOTAL);
    let footer = |lines: Vec<String>| {
        lines
            .into_iter()
            .rfind(|l| l.contains("deepseek-v4"))
            .unwrap_or_default()
    };
    let wide = footer(tui.lines());
    assert_eq!(right_cells(&wide), [CONTEXT, TOTAL], "{wide:?}");
    assert!(
        !wide.contains(['○', '◔', '◑', '◕', '●']),
        "平常不画环：{wide:?}"
    );
    // 收的先后：前面的没收，后面的就不许收。
    let mut seen = Vec::new();
    for cols in (20..=80).rev() {
        tui.resize(30, cols);
        tui.pump(Duration::from_millis(120));
        let row = footer(tui.lines());
        println!("{cols:>3} 列 |{}|", row.trim_end());
        let right = right_cells(&row);
        let shown = [
            right.iter().any(|c| c == TOTAL),
            row.contains("开放权限"),
            row.contains(WITH_PROVIDER),
            right.iter().any(|c| c == CONTEXT),
        ];
        for later in 1..shown.len() {
            assert!(
                !shown[later - 1] || shown[later],
                "{cols} 列：先收的还在、后收的先没了：{row:?}"
            );
        }
        // 右边是整格整格收的：累计要么整格在，要么一个字都不剩；上下文要么在，要么右边整段空着。
        assert!(
            shown[0] || !row.contains('Σ'),
            "{cols} 列：累计留了半截：{row:?}"
        );
        assert!(
            shown[3] || !row.trim_end().ends_with(|c: char| c.is_ascii_digit()),
            "{cols} 列：上下文留了半截：{row:?}"
        );
        seen.push(shown);
    }
    for stage in 0..4 {
        assert!(
            seen.iter()
                .any(|s| s[..stage].iter().all(|v| !v) && s[stage..].iter().all(|v| *v)),
            "应该有一个宽度正好收到第 {stage} 样：{seen:?}"
        );
    }
}
