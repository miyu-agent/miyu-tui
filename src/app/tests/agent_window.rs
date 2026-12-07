//! 子代理状态行露着的那一截跟着焦点滚（`agent_window.rs`，2026-12-07 验收：20 个子代理时焦点停在第 5 个，「还有 15 个」
//! 进不去、滚轮没用，后面的看不了也停不了）。

use ratatui::crossterm::event::{
    Event, KeyCode, KeyEvent, KeyModifiers, MouseEvent, MouseEventKind,
};
use ratatui::layout::Rect;
use tokio::sync::mpsc::UnboundedReceiver;

use crate::app::App;
use crate::app::test_support::app;
use crate::core::{Command, JobStart, Push, Update};
use crate::focus::Focus;
use crate::transcript::Link;

fn press(app: &mut App, code: KeyCode) {
    app.handle(Event::Key(KeyEvent::new(code, KeyModifiers::NONE)));
}

fn wheel(app: &mut App, kind: MouseEventKind, row: u16) {
    app.mouse(MouseEvent {
        kind,
        column: 10,
        row,
        modifiers: KeyModifiers::NONE,
    });
}

/// 看着主会话 `m`，它派了 20 个子代理：任务 `j1`…`j20`、子会话 `c1`…`c20`。
fn twenty() -> (App, UnboundedReceiver<Command>) {
    let (mut app, sent) = app();
    app.talk.transcript.link = Link::Ready;
    app.talk.transcript.session = Some("m".into());
    for i in 1..=20 {
        let start = JobStart {
            call_id: String::new(),
            job: format!("j{i}"),
            agent: true,
            title: format!("代理{i}"),
            session: Some(format!("c{i}")),
            foreground: false,
            fork: false,
        };
        app.core(Update::Push(Push::JobStarted(start)));
    }
    (app, sent)
}

fn drain(sent: &mut UnboundedReceiver<Command>) -> Vec<Command> {
    std::iter::from_fn(|| sent.try_recv().ok()).collect()
}

#[test]
fn the_focus_reaches_every_agent_and_the_shown_rows_follow_it() {
    let (mut app, mut sent) = twenty();
    assert_eq!(app.config.layout.agent_rows, 5, "露 5 行");
    press(&mut app, KeyCode::Down);
    assert_eq!(app.typing.focus, Focus::Agent(0), "先到主会话那一行");
    for _ in 0..5 {
        press(&mut app, KeyCode::Down);
    }
    assert_eq!(app.typing.focus, Focus::Agent(5));
    assert_eq!(app.seen().agents_top(), 0, "前 5 个里不滚");
    press(&mut app, KeyCode::Down);
    assert_eq!(app.typing.focus, Focus::Agent(6), "原来停在第 5 个");
    assert_eq!(app.seen().agents_top(), 1, "整块往下滚一行");
    for _ in 0..20 {
        press(&mut app, KeyCode::Down);
    }
    assert_eq!(app.typing.focus, Focus::Agent(20), "走到第 20 个就停");
    assert_eq!(app.seen().agents_top(), 15, "露最后 5 个");
    // x 停的是焦点那一个，照派它的会话发。
    drain(&mut sent);
    press(&mut app, KeyCode::Char('x'));
    let stops: Vec<(Option<String>, String)> = drain(&mut sent)
        .into_iter()
        .filter_map(|c| match c {
            Command::Stop { session, job } => Some((session, job)),
            _ => None,
        })
        .collect();
    assert_eq!(stops, [(Some("m".to_string()), "j20".to_string())]);
    // 往上走：到露着的第一行上面，整块往上滚一行。
    let (mut app, _sent) = twenty();
    app.typing.focus = Focus::Agent(20);
    app.typing.agents_top = 15;
    for _ in 0..5 {
        press(&mut app, KeyCode::Up);
    }
    assert_eq!(app.typing.focus, Focus::Agent(15));
    assert_eq!(app.seen().agents_top(), 14);
    // Enter 切进焦点那一个。
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.talk.viewing(), Some("c15"));
}

#[test]
fn the_wheel_scrolls_the_shown_rows_and_a_click_hits_the_row_under_it() {
    let (mut app, mut sent) = twenty();
    // 空行、主会话、5 行、收起来的一行，从第 20 行起。
    app.screen.areas.agents = Rect::new(0, 20, 80, 8);
    for _ in 0..3 {
        wheel(&mut app, MouseEventKind::ScrollDown, 22);
    }
    assert_eq!(app.seen().agents_top(), 3, "滚轮往下滚三行");
    for _ in 0..30 {
        wheel(&mut app, MouseEventKind::ScrollDown, 22);
    }
    assert_eq!(app.seen().agents_top(), 15, "到头停");
    wheel(&mut app, MouseEventKind::ScrollUp, 22);
    assert_eq!(app.seen().agents_top(), 14);
    // 露着的第一行（第 22 行）是列着的第 15 个。
    drain(&mut sent);
    wheel(
        &mut app,
        MouseEventKind::Down(ratatui::crossterm::event::MouseButton::Left),
        22,
    );
    assert_eq!(app.talk.viewing(), Some("c15"), "点的是露着的那一行");
    // 焦点停在子代理上被滚出去的：拉回露着的那一截，不然画的时候又滚回去。
    let (mut app, _sent) = twenty();
    app.screen.areas.agents = Rect::new(0, 20, 80, 8);
    app.typing.focus = Focus::Agent(1);
    wheel(&mut app, MouseEventKind::ScrollDown, 23);
    wheel(&mut app, MouseEventKind::ScrollDown, 23);
    assert_eq!(app.seen().agents_top(), 2);
    assert_eq!(app.typing.focus, Focus::Agent(3), "焦点跟到露着的第一行");
    // 「还有 N 个」那一行点不动。
    let before = app.talk.viewing().map(str::to_owned);
    wheel(
        &mut app,
        MouseEventKind::Down(ratatui::crossterm::event::MouseButton::Left),
        27,
    );
    assert_eq!(app.talk.viewing().map(str::to_owned), before);
}
