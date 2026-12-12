//! 界面这一层的行为（不经伪终端）。

use super::new_session::Kind;
use super::test_support::app;
use crate::core::Persona;
use crate::transcript::Link;

fn persona(id: &str, name: &str) -> Persona {
    Persona {
        id: id.into(),
        name: Some(name.into()),
        summary: None,
        problem: None,
        avatar: None,
        seed: None,
        seeds: None,
        tokens: None,
    }
}

#[test]
fn new_session_uses_defaults_without_opening_persona_box_and_command_opens_it() {
    // 新会话不再自动弹出人格和预设框，直接使用默认人格（未设为无人格）和默认预设；需要修改时用 `/persona` 打开。
    let (mut app, _sent) = app();
    app.listed(Kind::Persona, vec![persona("pirate", "海盗")]);
    assert!(app.boxes.panel.is_none(), "默认未读到前不开框");
    app.talk.transcript.link = Link::Ready;
    app.picks_configured(None, None);
    assert!(app.boxes.panel.is_none(), "新会话不自动弹人格框");
    assert_eq!(app.talk.persona.chosen.as_deref(), Some(""));
    // `/persona` 手动开框，前面照样加「无人格」；核心的新列表到了照它换，光标不越界。
    app.pick_command(Kind::Persona, None);
    let Some(super::Panel::Pick { kind, selected }) = app.boxes.panel else {
        panic!("/persona 应打开人格框：{:?}", app.boxes.panel);
    };
    assert_eq!(kind, Kind::Persona);
    let names: Vec<&str> = app
        .talk
        .persona
        .list
        .iter()
        .flatten()
        .map(Persona::label)
        .collect();
    assert_eq!(names, ["无人格", "海盗"], "前面照样加「无人格」");
    assert_eq!(selected, 0);
    app.listed(Kind::Persona, vec![]);
    app.listed(Kind::Persona, vec![persona("captain", "船长")]);
    let Some(super::Panel::Pick { selected, .. }) = app.boxes.panel else {
        panic!("框还开着");
    };
    let names: Vec<&str> = app
        .talk
        .persona
        .list
        .iter()
        .flatten()
        .map(Persona::label)
        .collect();
    assert_eq!(names, ["无人格", "船长"]);
    assert!(selected < names.len());
}

#[test]
fn persona_command_allows_picking_and_sets_default_on_enter() {
    let (mut app, mut sent) = app();
    assert_ne!(app.talk.transcript.link, Link::Ready);
    app.boxes.welcome_known = true;
    app.listed(Kind::Persona, vec![persona("pirate", "海盗")]);
    assert!(app.boxes.panel.is_none(), "没连上也不自动弹人格框");
    app.pick_command(Kind::Persona, None);
    assert!(
        matches!(
            app.boxes.panel,
            Some(super::Panel::Pick {
                kind: Kind::Persona,
                ..
            })
        ),
        "/persona 打开人格框：{:?}",
        app.boxes.panel
    );
    let enter = |code| {
        ratatui::crossterm::event::KeyEvent::new(
            code,
            ratatui::crossterm::event::KeyModifiers::NONE,
        )
    };
    app.pick_key(
        Kind::Persona,
        1,
        enter(ratatui::crossterm::event::KeyCode::Enter),
    );
    let cmds: Vec<_> = std::iter::from_fn(|| sent.try_recv().ok()).collect();
    assert!(
        cmds.iter()
            .any(|c| matches!(c, crate::core::Command::Persona(id) if id == "pirate")),
        "应切换当前会话人格：{cmds:?}"
    );
    assert!(
        cmds.iter().any(|c| matches!(
            c,
            crate::core::Command::SetDefault { key, value }
                if key == "persona.default" && value == "pirate"
        )),
        "Enter 应写入默认人格：{cmds:?}"
    );
}

mod agent_window;
mod bill;
mod context_cap;
mod drawer_hover;
mod drawer_rows;
mod effort;
mod esc_pairs;
mod files_page;
mod foreign_queued;
mod jump_older;
mod link_hover;
mod listed;
mod loop_held;
mod model_switch;
mod models_changed;
mod notices;
mod old_todos;
mod pools;
mod prefix;
mod quota;
mod recent;
mod rename;
mod side_blocks;
mod skill_word;
mod spoken;
mod status;
mod status_words;
mod switching;
mod terminal_back;
mod theme_auto;
mod tiny_window;
mod too_long;
mod unread;
mod unseen;
mod usage_keys;
mod user_bar;
mod venue;
mod voice_clips;
mod woken_agents;
mod workspace_moved;
