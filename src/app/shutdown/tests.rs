//! `/shutdown`（蓝图「停止核心并退出」）：先问，点了才请核心停，断了线才退出；取消、没连上的什么都不停。

use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Position, Rect};
use serde_json::json;
use tokio::sync::mpsc::UnboundedReceiver;

use super::SHUTDOWN_TAG;
use crate::app::{App, Panel, test_support::app};
use crate::core::{Command, Refusal, Update};
use crate::transcript::Link;

fn press(app: &mut App, code: KeyCode) {
    app.key(KeyEvent::new(code, KeyModifiers::NONE));
}

/// 挪到「停止并退出」按下去。
fn stop(app: &mut App) {
    press(app, KeyCode::Left);
    press(app, KeyCode::Enter);
}

/// 连着核心、会话开着，打了 `/shutdown`。
fn asked() -> (App, UnboundedReceiver<Command>) {
    let (mut app, sent) = app();
    app.talk.transcript.session = Some("s1".into());
    app.talk.transcript.link = Link::Ready;
    shutdown(&mut app);
    (app, sent)
}

fn shutdown(app: &mut App) {
    let spec = app.config.commands.find("shutdown").cloned();
    app.run(&spec.expect("登记了"), None);
}

/// 发了几条 `core.stop`。
fn stops(sent: &mut UnboundedReceiver<Command>) -> usize {
    std::iter::from_fn(|| sent.try_recv().ok())
        .filter(|c| matches!(c, Command::Ask { method, .. } if *method == "core.stop"))
        .count()
}

#[test]
fn it_asks_first_then_stops_the_core_and_quits_once_the_core_is_gone() {
    let (mut app, mut sent) = asked();
    assert_eq!(app.boxes.panel, Some(Panel::Shutdown { button: 1 }));
    assert_eq!(stops(&mut sent), 0, "没点不停");
    stop(&mut app);
    assert_eq!(stops(&mut sent), 1);
    assert_eq!(app.boxes.panel, None);
    assert_eq!(app.talk.transcript.link, Link::Stopping);
    app.core(Update::Answer {
        tag: SHUTDOWN_TAG,
        result: Ok(json!({})),
    });
    assert!(!app.quit, "核心答应了，还没停好");
    app.core(Update::Disconnected);
    assert!(app.quit, "断了线就是停好了");
}

#[test]
fn a_core_that_hangs_up_before_answering_still_counts_as_stopped() {
    let (mut app, _sent) = asked();
    stop(&mut app);
    app.core(Update::Disconnected);
    assert!(app.quit);
}

#[test]
fn a_core_that_never_goes_away_can_still_be_left_with_ctrl_d() {
    let (mut app, _sent) = asked();
    stop(&mut app);
    app.core(Update::Answer {
        tag: SHUTDOWN_TAG,
        result: Ok(json!({})),
    });
    assert!(!app.quit);
    let words = &app.config.text.shutdown.working;
    assert!(words.contains("Ctrl+D"), "左下角写着怎么走：{words}");
    app.handle(Event::Key(KeyEvent::new(
        KeyCode::Char('d'),
        KeyModifiers::CONTROL,
    )));
    assert!(app.quit);
}

#[test]
fn cancel_esc_and_a_second_enter_stop_nothing_and_a_later_disconnect_does_not_quit() {
    for keys in [
        &[KeyCode::Esc][..],
        &[KeyCode::Enter],
        &[KeyCode::Left, KeyCode::Right, KeyCode::Enter],
    ] {
        let (mut app, mut sent) = asked();
        for key in keys {
            press(&mut app, *key);
        }
        assert_eq!(stops(&mut sent), 0, "{keys:?}");
        assert_eq!(app.boxes.panel, None);
        app.core(Update::Disconnected);
        assert!(!app.quit, "取消了：断线照常重连");
    }
}

#[test]
fn a_refused_stop_says_why_and_stays() {
    let (mut app, _sent) = asked();
    stop(&mut app);
    app.core(Update::Answer {
        tag: SHUTDOWN_TAG,
        result: Err(Refusal {
            reason: Some("local_only".into()),
            message: "只有本机能停".into(),
            data: json!({}),
        }),
    });
    assert_eq!(app.talk.transcript.link, Link::Ready);
    let note = app.typing.notice.as_ref().map(|n| n.text.as_str());
    assert_eq!(note, Some("停止核心失败：只有本机能停"));
    app.core(Update::Disconnected);
    assert!(!app.quit);
}

#[test]
fn an_already_stopped_core_just_quits() {
    let (mut app, mut sent) = app();
    app.talk.transcript.link = Link::Stopped("核心已停止".into());
    shutdown(&mut app);
    assert!(app.quit, "没有要停的，也不拉起来再停");
    assert_eq!(stops(&mut sent), 0);
}

#[test]
fn without_a_connection_it_says_so_and_queues_nothing() {
    for link in [
        Link::Connecting,
        Link::Starting,
        Link::Reconnecting,
        Link::Down("连不上".into()),
    ] {
        let (mut app, mut sent) = app();
        app.talk.transcript.link = link.clone();
        shutdown(&mut app);
        assert_eq!(app.boxes.panel, None, "{link:?}");
        assert!(!app.quit, "{link:?}");
        assert!(app.typing.notice.is_some(), "{link:?}");
        assert_eq!(stops(&mut sent), 0, "{link:?}");
    }
}

#[test]
fn the_core_going_away_while_the_box_is_open_is_noticed_when_pressed() {
    let (mut app, mut sent) = asked();
    app.talk.transcript.link = Link::Reconnecting;
    stop(&mut app);
    assert_eq!(stops(&mut sent), 0, "不排着：连上了才停就晚了");
    assert!(!app.quit);
}

#[test]
fn clicking_a_button_presses_it() {
    let (mut app, mut sent) = asked();
    // 框画在这里：按钮在第 5 行（`ui/shutdown.rs`），行首空两格。
    app.screen.areas.menu = Rect::new(0, 10, 60, 7);
    app.screen.areas.menu_text = Rect::new(1, 11, 58, 5);
    app.screen.panel_rows = vec![None, None, None, None, Some(0)];
    assert!(app.shutdown_click(Position::new(4, 11), true), "点在框里");
    assert!(app.boxes.panel.is_some(), "没点中按钮的不关");
    // 「[ 停止并退出 ]」从第 3 列起占 14 列。
    assert!(app.shutdown_click(Position::new(4, 15), true));
    assert_eq!(stops(&mut sent), 1);
}
