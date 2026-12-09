//! 待办撤了（2026-12-09，核心撤了 `todowrite`）以后的老会话：日志里的 `todos.changed`、订阅回应里的 `todos` 读到也不画，
//! 不报错；正文照常（她调过的那一次工具照常写在时间线里）。

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use serde_json::{Value, json};

use super::app;
use crate::app::App;
use crate::core::{Push, Update, read_live, read_replayed};

const AT: &str = "2026-11-20T08:00:00Z";

/// 带 `todos` 的一格：老核心的 `todos.changed` 正文、订阅回应里都是这个样子。
fn todos() -> Value {
    json!([
        {"content": "改掉那个错", "status": "in_progress"},
        {"content": "跑测试", "status": "pending"}
    ])
}

fn changed(seq: u64) -> Value {
    json!({"seq": seq, "at": AT, "kind": "todos.changed", "turn": 2, "body": {"todos": todos()}})
}

/// 老核心那一轮：你说一句，她调 `todowrite`，核心推 `todos.changed`，她再答一句。
fn old_turn() -> Vec<Value> {
    let call = json!({"todos": todos()}).to_string();
    vec![
        json!({"seq": 1, "at": AT, "kind": "message.user", "by": {"kind": "person"},
               "body": {"blocks": [{"type": "text", "text": "排一下要做的"}]}}),
        json!({"seq": 2, "at": AT, "kind": "turn.started", "turn": 2, "body": {"trigger": 1}}),
        json!({"seq": 3, "at": AT, "kind": "message.assistant", "turn": 2, "by": {"kind": "model"},
               "body": {"blocks": [{"type": "tool_call", "call_id": "c1", "name": "todowrite", "args": call}]}}),
        json!({"seq": 4, "at": AT, "kind": "tool.result", "turn": 2, "by": {"kind": "tool", "call_id": "c1"},
               "body": {"call_id": "c1", "status": "ok", "blocks": [{"type": "text", "text": "ok"}]}}),
        changed(5),
        json!({"seq": 6, "at": AT, "kind": "message.assistant", "turn": 2, "by": {"kind": "model"},
               "body": {"blocks": [{"type": "text", "text": "列好了。"}]}}),
        json!({"seq": 7, "at": AT, "kind": "turn.ended", "turn": 2, "body": {"reason": "completed"}}),
    ]
}

fn to(app: &mut App, update: Update) {
    app.core(Update::Elsewhere {
        session: "s1".into(),
        update: Box::new(update),
    });
}

/// 画几帧（正文的行在后面几帧才排好），交回每一行；宽字后面那一格不算。
fn screen(app: &mut App) -> Vec<String> {
    let (width, height) = (120, 40);
    let mut term = Terminal::new(TestBackend::new(width, height)).unwrap();
    for _ in 0..3 {
        term.draw(|f| crate::ui::draw(f, app)).unwrap();
    }
    let buffer = term.backend().buffer().clone();
    (0..height)
        .map(|y| {
            let mut line = String::new();
            let mut skip = false;
            for x in 0..width {
                let symbol = buffer[(x, y)].symbol();
                if !std::mem::take(&mut skip) {
                    line.push_str(symbol);
                    skip = unicode_width::UnicodeWidthStr::width(symbol) == 2;
                }
            }
            line
        })
        .collect()
}

#[test]
fn old_todo_events_are_read_as_nothing() {
    // 协议那一层：读到也忽略，不变成任何推送。
    assert!(read_live(&[changed(5)]).is_empty(), "流出来的");
    // 补发的每条前面照它的时刻垫一条钟（`replay.rs`），别的什么都没有。
    let replayed = read_replayed(&[changed(5)]);
    assert!(
        replayed.iter().all(|p| matches!(p, Push::Clock(_))),
        "补发的：{replayed:?}"
    );
}

#[test]
fn an_old_session_with_todos_replays_without_drawing_them() {
    let (mut app, _sent) = app();
    // 引导、人格都读过了：画正文，不画引导、人格框。
    app.boxes.welcome_known = true;
    app.boxes.personas_known = true;
    app.core(Update::Ready("s1".into()));
    for push in read_replayed(&old_turn()) {
        to(&mut app, Update::Push(push));
    }
    to(&mut app, Update::Paged(false));
    // 接着又流来一条（老核心在跑着的会话）。
    for push in read_live(&[changed(8)]) {
        to(&mut app, Update::Push(push));
    }
    let said: Vec<&str> = app
        .talk
        .transcript
        .entries
        .iter()
        .map(|e| e.text.as_str())
        .collect();
    assert!(said.contains(&"列好了。"), "读进了正文：{said:?}");
    let lines = screen(&mut app);
    let all = lines.join("\n");
    assert!(all.contains("列好了。"), "正文照常：\n{all}");
    assert!(
        !all.contains("待办 0/2") && !all.contains("■ 改掉那个错") && !all.contains("☐ 跑测试"),
        "不画待办：\n{all}"
    );
}
