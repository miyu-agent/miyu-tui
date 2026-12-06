//! shell 里她答完（`shellhook say`）：末尾信息行（时刻、模型、用时）和下一个提示符之间空一行（2026-12-06 主人）。伪终端里跑
//! `shellhook say`、真核心、假模型，等它收工，看光标停在信息行下面隔一行的地方。

mod support;

use std::time::{Duration, Instant};

use miyu_session::testkit::{Play, Script};
use support::Home;

#[test]
fn a_blank_line_follows_the_closing_info_row() {
    let home = Home::new(Script::new([Play::Says("答完了。")]));
    let input = home.root().join("said");
    std::fs::write(&input, "你好").expect("写得进去");
    let input = input.display().to_string();
    let mut tui = home.tui_args_with("zh_CN.UTF-8", &["shellhook", "say", "--input", &input], &[]);
    tui.wait_for("答完了。");
    let end = Instant::now() + Duration::from_secs(20);
    while !tui.exited() {
        assert!(
            Instant::now() < end,
            "等不到收工：\n{}",
            tui.lines().join("\n")
        );
        tui.pump(Duration::from_millis(50));
    }
    let lines = tui.lines();
    let last = lines
        .iter()
        .rposition(|l| !l.trim().is_empty())
        .expect("印了东西");
    let answer = lines
        .iter()
        .position(|l| l.contains("答完了。"))
        .expect("印了回答");
    assert!(last > answer, "最后一行是信息行：\n{}", lines.join("\n"));
    let (row, _) = tui.cursor();
    assert_eq!(
        usize::from(row),
        last + 2,
        "信息行下面空一行，光标在再下一行：\n{}",
        lines.join("\n")
    );
}
