//! 伪终端里的端到端测试：macOS 自带的「终端」把输入法预编辑插进光标那一行，后面的字被挤出窗口，收回来时那几格空着
//! （2026-12-02 主人在 Mac 上报）。这个终端里收到下一个键，界面把输入框那几行整行重写，挤掉的补回来（`src/preedit.rs`）。
#![cfg(unix)]

mod support;

use std::time::{Duration, Instant};

use miyu_session::testkit::Script;
use support::{COLS, Home};

#[test]
fn a_row_squeezed_by_the_preedit_comes_back_on_the_next_key() {
    let home = Home::new(Script::new([]));
    let mut tui = home.tui_with("zh_CN.UTF-8", &[("TERM_PROGRAM", "Apple_Terminal")]);
    tui.wait_for("开放权限");
    tui.type_text("ab");
    tui.wait_for("ab");
    tui.pump(Duration::from_millis(300));
    let (row, col) = tui.cursor();
    // 光标后面这一截（提示、右边框）原来的样子：挤掉以后要补回来的。
    let tail =
        |tui: &support::Tui| -> Vec<String> { (col + 1..COLS).map(|x| tui.cell(row, x)).collect() };
    let before = tail(&tui);
    assert!(
        before.iter().any(|c| !c.trim().is_empty()),
        "光标后面要有字，不然测不出：\n{}",
        tui.lines().join("\n")
    );
    // 「终端」收回预编辑：光标往后那几格成了空的。
    tui.squeeze(row, col);
    // 拼音上屏成「c」：一个按键。
    tui.type_text("c");
    let end = Instant::now() + support::WAIT;
    while tail(&tui) != before {
        assert!(
            Instant::now() < end,
            "挤掉的没补回来：第 {row} 行是「{}」，原来是「{}」",
            tui.lines()[usize::from(row)],
            before.concat()
        );
        tui.pump(Duration::from_millis(100));
    }
    assert_eq!(tui.cell(row, col), "c");
}
