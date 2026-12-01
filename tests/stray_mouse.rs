//! 伪终端里的端到端测试：鼠标上报没一口气读到、拆散成按键时，认回鼠标，不打进输入框（`reader/stray_mouse.rs`）。
//! 2026-12-01 主人在 Windows Terminal、PowerShell 里点界面，输入框里出现 `[<35;11;23M[<35;10;23M`。

mod support;

use std::time::Duration;

use miyu_session::testkit::Script;
use support::Home;

#[test]
fn a_split_mouse_report_is_not_typed_into_the_input_box() {
    let home = Home::new(Script::new([]));
    let mut tui = home.tui("zh_CN.UTF-8");
    tui.wait_for("Tab 切换权限级别");
    tui.type_text("ab");
    // 打头的 ESC 读丢了（Windows 上看到的样子）：只剩后半截。
    tui.key(b"[<35;11;23M[<35;10;23M");
    // ESC 单独先到、后半截隔几毫秒才到（落在两次读里）：crossterm 先交一个 `Esc`，后面的照字交。
    tui.send(b"\x1b");
    std::thread::sleep(Duration::from_millis(5));
    tui.key(b"[<35;12;23M");
    tui.pump(Duration::from_millis(200));
    assert_eq!(
        tui.input(),
        "ab",
        "鼠标上报打进了输入框：\n{}",
        tui.lines().join("\n")
    );
    // 人打的方括号照打。
    tui.type_text("[x]");
    tui.pump(Duration::from_millis(200));
    assert_eq!(tui.input(), "ab[x]", "{}", tui.lines().join("\n"));
}
