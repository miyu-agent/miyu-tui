//! 别处来的、排着的话（WD-2，照 LiteMiyu `c742edf`，2026-12-05 主人同意）：照样画在排队那几行，但点不撤回、`/undo`
//! 不撤它、`Ctrl+Enter` 不当它是排着的去打断。只有你在这个界面发的那几句能撤、能催。

use std::time::Instant;

use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
use tokio::sync::mpsc::UnboundedReceiver;

use crate::app::App;
use crate::app::test_support::app;
use crate::core::Command;
use crate::transcript::Link;

/// 在回答的界面，排着一句别的会话发来的话（序号 7）。
fn answering_with_foreign() -> (App, UnboundedReceiver<Command>) {
    let (mut app, sent) = app();
    app.talk.transcript.link = Link::Ready;
    app.talk.transcript.session = Some("s1".into());
    app.talk.transcript.running = Some(Instant::now());
    app.talk
        .transcript
        .foreign(Some(7), "从 B 收到消息".into(), "B 的话".into());
    (app, sent)
}

/// 你在这个界面又排了一句（序号 `seq`）。
fn queue_own(app: &mut App, seq: u64) {
    app.talk.transcript.user("我的话".into(), Vec::new());
    let entry = app.talk.transcript.entries.last_mut().unwrap();
    assert!(entry.queued, "在回答时说的排着");
    entry.seq = Some(seq);
}

fn drain(sent: &mut UnboundedReceiver<Command>) -> Vec<Command> {
    std::iter::from_fn(|| sent.try_recv().ok()).collect()
}

fn ctrl_enter(app: &mut App) {
    app.handle(Event::Key(KeyEvent::new(
        KeyCode::Enter,
        KeyModifiers::CONTROL,
    )));
}

#[test]
fn ctrl_enter_does_not_interrupt_for_a_message_from_elsewhere() {
    let (mut app, mut sent) = answering_with_foreign();
    assert_eq!(
        app.talk.transcript.queued().count(),
        1,
        "别处来的照样排着、画着"
    );
    ctrl_enter(&mut app);
    let got = drain(&mut sent);
    assert!(
        !got.iter().any(|c| matches!(c, Command::Interrupt { .. })),
        "只有别处来的排着：不打断，{got:?}"
    );
    queue_own(&mut app, 8);
    ctrl_enter(&mut app);
    assert!(
        drain(&mut sent)
            .iter()
            .any(|c| matches!(c, Command::Interrupt { send: true })),
        "有你排着的才打断"
    );
}

#[test]
fn a_click_does_not_withdraw_a_message_from_elsewhere() {
    let (mut app, mut sent) = answering_with_foreign();
    queue_own(&mut app, 8);
    assert_eq!(app.withdrawable(0), None, "第一行是别处来的");
    assert_eq!(app.withdrawable(1), Some(8));
    app.withdraw(0);
    assert!(drain(&mut sent).is_empty(), "点别处来的那行什么都不发");
    app.withdraw(1);
    assert!(matches!(
        drain(&mut sent).as_slice(),
        [Command::Withdraw(Some(8))]
    ));
}

#[test]
fn undo_takes_back_your_latest_queued_message_not_one_from_elsewhere() {
    let (mut app, mut sent) = answering_with_foreign();
    app.undo();
    assert!(
        matches!(drain(&mut sent).as_slice(), [Command::Revert]),
        "只有别处来的排着：照没有排着的撤上一轮"
    );
    queue_own(&mut app, 8);
    app.talk
        .transcript
        .foreign(Some(9), "从 B 收到消息".into(), "B 又说".into());
    app.undo();
    assert!(
        matches!(drain(&mut sent).as_slice(), [Command::Withdraw(Some(8))]),
        "别处来的排在后面也撤你的那句"
    );
}
