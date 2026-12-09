//! 伪终端里的端到端测试：待办撤了以后（2026-12-09，核心撤了 `todowrite`），核心推来的 `todos.changed`、订阅回应里的
//! `todos` 读到也不画，回答照常。钉住的核心还带着 `todowrite`，这里照旧让她调一次，好让核心真把这两样交过来；核心升过
//! 撤掉它的那一版以后，这一步变成调一件不认识的工具，断言照样成立。

mod support;

use miyu_session::testkit::{Play, Script};
use support::Home;

/// 画面里有没有原来待办那一块的样子：标题「待办 0/2」、带记号的几项（默认主题的 `■`、`☐`）。时间线里那一次工具调用照常
/// 写（老日志里的也是），不算。
fn shows_todos(tui: &support::Tui) -> bool {
    tui.shows("待办 0/2") || tui.shows("■ 改掉那个错") || tui.shows("☐ 跑测试")
}

#[test]
fn todos_from_the_core_are_not_drawn_live_or_when_coming_back() {
    let args = serde_json::json!({"todos": [
        {"content": "改掉那个错", "status": "in_progress"},
        {"content": "跑测试", "status": "pending"}
    ]})
    .to_string();
    let script = Script::new([
        Play::Calls(vec![("todowrite".into(), args)]),
        Play::Says("列好了。"),
    ]);
    let home = Home::with_tools(script, "[ui]\nstartup = \"recent\"\n");
    let mut first = home.tui("zh_CN.UTF-8");
    first.wait_for("开放权限");
    first.say("排一下要做的");
    first.wait_for("列好了。");
    first.pump(std::time::Duration::from_millis(500));
    assert!(
        !shows_todos(&first),
        "推来的待办不画：\n{}",
        first.lines().join("\n")
    );
    drop(first);
    // 回到会话：订阅回应里带着 `todos`，补发的那一页里有 `todos.changed`。
    let mut again = home.tui("zh_CN.UTF-8");
    again.wait_for("列好了。");
    again.pump(std::time::Duration::from_millis(500));
    assert!(
        !shows_todos(&again),
        "回到会话也不画：\n{}",
        again.lines().join("\n")
    );
}
