//! 新会话直接使用默认人格和预设（不再自动弹框）；默认预设不可用时才弹预设框。
//! 同时测 `/persona`、`/preset` 框里 `Enter` 切换并设默认、`s`/`Ctrl+S` 只切换当前会话。

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use serde_json::Value;

use super::super::Panel;
use super::super::test_support::app;
use super::Kind;
use crate::core::{Command, Persona};
use crate::transcript::Link;

fn row(id: &str, problem: Option<&str>) -> Persona {
    Persona {
        id: id.into(),
        name: Some(id.into()),
        summary: None,
        problem: problem.map(Into::into),
        avatar: None,
        seed: None,
        seeds: None,
        tokens: None,
    }
}

#[test]
fn a_new_session_takes_the_defaults_without_asking_when_told_to() {
    let (mut app, _sent) = app();
    app.talk.transcript.link = Link::Ready;
    app.config.layout.auto_pick = true;
    app.listed(
        Kind::Persona,
        vec![row("pirate", None), row("captain", None)],
    );
    assert!(
        app.boxes.panel.is_none(),
        "默认的还没读到：不开框，也不乱选"
    );
    assert!(app.talk.persona.chosen.is_none());
    app.picks_configured(Some("captain".into()), Some("work".into()));
    app.listed(Kind::Preset, vec![row("chat", None), row("work", None)]);
    assert!(app.boxes.panel.is_none(), "{:?}", app.boxes.panel);
    assert_eq!(app.talk.persona.chosen.as_deref(), Some("captain"));
    assert_eq!(app.talk.preset.chosen.as_deref(), Some("work"));
    // `/new`：照样不问。
    app.forget_picks_with(None);
    app.listed(
        Kind::Persona,
        vec![row("pirate", None), row("captain", None)],
    );
    app.listed(Kind::Preset, vec![row("chat", None), row("work", None)]);
    assert!(app.boxes.panel.is_none());
    assert_eq!(app.talk.preset.chosen.as_deref(), Some("work"));
}

#[test]
fn no_default_persona_means_none_and_an_unusable_default_preset_still_asks() {
    let (mut app, _sent) = app();
    app.talk.transcript.link = Link::Ready;
    app.config.layout.auto_pick = true;
    app.picks_configured(None, Some("work".into()));
    app.listed(Kind::Persona, vec![row("pirate", None)]);
    app.listed(
        Kind::Preset,
        vec![row("chat", None), row("work", Some("坏了"))],
    );
    assert_eq!(
        app.talk.persona.chosen.as_deref(),
        Some(""),
        "没设默认人格的是无人格"
    );
    assert!(
        matches!(
            app.boxes.panel,
            Some(Panel::Pick {
                kind: Kind::Preset,
                ..
            })
        ),
        "默认的预设用不了：照旧开框选"
    );
}

#[test]
fn the_setting_arriving_late_closes_an_untouched_box() {
    let (mut app, _sent) = app();
    app.talk.transcript.link = Link::Ready;
    app.picks_configured(Some("captain".into()), Some("work".into()));
    app.listed(
        Kind::Persona,
        vec![row("pirate", None), row("captain", None)],
    );
    assert!(
        matches!(app.boxes.panel, Some(Panel::Pick { .. })),
        "设置还没读到：照常开框"
    );
    app.config.layout.auto_pick = true;
    app.auto_pick_read();
    assert!(app.boxes.panel.is_none());
    assert_eq!(app.talk.persona.chosen.as_deref(), Some("captain"));
}

#[test]
fn enter_sets_default_and_s_switches_only_for_persona_and_preset() {
    let (mut app, mut sent) = app();
    app.talk.transcript.link = Link::Ready;
    app.config.layout.auto_pick = true;
    app.picks_configured(Some("pirate".into()), Some("chat".into()));
    app.listed(
        Kind::Persona,
        vec![row("pirate", None), row("captain", None)],
    );
    app.listed(Kind::Preset, vec![row("chat", None), row("work", None)]);
    let drain = |rx: &mut tokio::sync::mpsc::UnboundedReceiver<Command>| -> Vec<Command> {
        std::iter::from_fn(|| rx.try_recv().ok()).collect()
    };
    let _ = drain(&mut sent);

    // `/persona` 打开后对第 2 行（captain，第 0 行是无人格）按 `s`：只切换当前会话，不写默认。
    app.pick_command(Kind::Persona, None);
    app.pick_key(
        Kind::Persona,
        2,
        KeyEvent::new(KeyCode::Char('s'), KeyModifiers::NONE),
    );
    assert_eq!(app.talk.persona.chosen.as_deref(), Some("captain"));
    let got = drain(&mut sent);
    assert!(
        !got.iter().any(|c| matches!(c, Command::SetDefault { .. })),
        "按 s 不写默认：{:?}",
        got
    );

    // 按 `Enter` 选第 0 行（无人格）：切换且把 `persona.default` 写成 null。
    app.pick_command(Kind::Persona, None);
    app.pick_key(
        Kind::Persona,
        0,
        KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE),
    );
    assert_eq!(app.talk.persona.chosen.as_deref(), Some(""));
    let got = drain(&mut sent);
    assert!(
        got.iter().any(|c| matches!(
            c,
            Command::SetDefault { key, value } if key == "persona.default" && *value == Value::Null
        )),
        "选无人格按 Enter 写 null 默认：{:?}",
        got
    );

    // `/preset work` 带名字直接切：同 Enter 写 `preset.default`。
    app.pick_command(Kind::Preset, Some("work"));
    assert_eq!(app.talk.preset.chosen.as_deref(), Some("work"));
    let got = drain(&mut sent);
    assert!(
        got.iter().any(|c| matches!(
            c,
            Command::SetDefault { key, value } if key == "preset.default" && *value == Value::String("work".into())
        )),
        "/preset 名字直接切并写默认：{:?}",
        got
    );
}
