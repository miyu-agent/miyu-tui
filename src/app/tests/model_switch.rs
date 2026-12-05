//! `/model` 照 LiteMiyu（2026-12-05 主人定）：`Enter` 换这个会话并设成默认，`Ctrl+S`（Vim 没在搜时 `s`）只换这个会话；
//! `/model 名字` 认得出唯一一个的直接换、认不出的放进搜索；默认写不进的弹「已切换，但默认没有保存」。`/effort 档位` 带参数直接换。

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tokio::sync::mpsc::UnboundedReceiver;

use super::super::test_support::app;
use crate::app::{App, Panel};
use crate::core::{Choice, ChoiceState, Command, Current, EffortList, Efforts, Update};

fn choice(reference: &str, name: &str) -> Choice {
    Choice {
        reference: reference.into(),
        name: name.into(),
        detail: String::new(),
        state: ChoiceState::Ok,
    }
}

fn all() -> Vec<Choice> {
    vec![
        choice("dev/opus-4", "Opus 4"),
        choice("dev/sonnet-4", "Sonnet 4"),
        choice("other/sonnet-4", "Sonnet 4"),
    ]
}

/// 正在用 `dev/opus-4`、默认也是它的一个会话。
fn using_opus() -> (App, UnboundedReceiver<Command>) {
    let (mut app, mut sent) = app();
    let current = Current {
        endpoint: Some("dev".into()),
        model: Some("opus-4".into()),
        reference: "dev/opus-4".into(),
        effort: None,
        effort_own: false,
    };
    app.talk
        .transcript
        .update(Update::CurrentModel(current), &app.config.text);
    app.link.default_chat = Some("dev/opus-4".into());
    while sent.try_recv().is_ok() {}
    (app, sent)
}

fn drained(sent: &mut UnboundedReceiver<Command>) -> Vec<Command> {
    std::iter::from_fn(|| sent.try_recv().ok()).collect()
}

/// 换了哪些：`(Configure 的引用, SetChat 的引用)`。
fn switched(sent: &mut UnboundedReceiver<Command>) -> (Vec<String>, Vec<String>) {
    let mut session = Vec::new();
    let mut default = Vec::new();
    for command in drained(sent) {
        match command {
            Command::Configure(r) => session.push(r),
            Command::SetChat(r) => default.push(r),
            _ => {}
        }
    }
    (session, default)
}

fn key(code: KeyCode, modifiers: KeyModifiers) -> KeyEvent {
    KeyEvent::new(code, modifiers)
}

/// 开框、交回一行行、挪到第 `down` 个。
fn open_on(app: &mut App, sent: &mut UnboundedReceiver<Command>, down: usize) {
    app.open_models(None);
    app.models_listed(all());
    for _ in 0..down {
        app.models_key(key(KeyCode::Down, KeyModifiers::NONE));
    }
    drained(sent);
}

#[test]
fn enter_switches_the_session_and_sets_the_default() {
    let (mut app, mut sent) = using_opus();
    open_on(&mut app, &mut sent, 1);
    app.models_key(key(KeyCode::Enter, KeyModifiers::NONE));
    assert_eq!(
        switched(&mut sent),
        (vec!["dev/sonnet-4".into()], vec!["dev/sonnet-4".into()])
    );
    assert!(app.boxes.panel.is_none(), "关框");
}

#[test]
fn ctrl_s_switches_only_this_session() {
    let (mut app, mut sent) = using_opus();
    open_on(&mut app, &mut sent, 1);
    app.models_key(key(KeyCode::Char('s'), KeyModifiers::CONTROL));
    assert_eq!(
        switched(&mut sent),
        (vec!["dev/sonnet-4".into()], vec![]),
        "不写默认"
    );
    assert!(app.boxes.panel.is_none());
}

#[test]
fn in_vim_mode_s_switches_only_this_session_unless_typing_a_search() {
    let (mut app, mut sent) = using_opus();
    app.config.layout.vim = true;
    open_on(&mut app, &mut sent, 1);
    app.models_key(key(KeyCode::Char('/'), KeyModifiers::NONE));
    app.models_key(key(KeyCode::Char('s'), KeyModifiers::NONE));
    assert_eq!(
        app.boxes.model_list.as_ref().map(|l| l.query.as_str()),
        Some("s"),
        "在搜索里是字"
    );
    assert_eq!(switched(&mut sent), (vec![], vec![]));
    app.models_key(key(KeyCode::Enter, KeyModifiers::NONE));
    app.models_key(key(KeyCode::Char('s'), KeyModifiers::NONE));
    let (session, default) = switched(&mut sent);
    assert_eq!(session.len(), 1, "收起搜索以后 s 只换这个会话");
    assert!(default.is_empty());
}

#[test]
fn in_arrow_mode_a_plain_s_is_typed_into_the_search() {
    let (mut app, mut sent) = using_opus();
    open_on(&mut app, &mut sent, 0);
    app.models_key(key(KeyCode::Char('s'), KeyModifiers::NONE));
    assert_eq!(
        app.boxes.model_list.as_ref().map(|l| l.query.as_str()),
        Some("s")
    );
    assert_eq!(switched(&mut sent), (vec![], vec![]));
}

#[test]
fn enter_on_the_model_in_use_still_makes_it_the_default() {
    let (mut app, mut sent) = using_opus();
    app.link.default_chat = Some("dev/sonnet-4".into());
    open_on(&mut app, &mut sent, 0);
    app.models_key(key(KeyCode::Enter, KeyModifiers::NONE));
    assert_eq!(
        switched(&mut sent),
        (vec![], vec!["dev/opus-4".into()]),
        "会话不再换，默认写成它"
    );
}

#[test]
fn a_named_model_is_switched_to_without_leaving_the_box_open() {
    let (mut app, mut sent) = using_opus();
    app.open_models(Some(" opu "));
    app.models_listed(all());
    assert_eq!(
        switched(&mut sent),
        (vec![], vec![]),
        "正在用、也是默认的：什么都不发"
    );
    assert!(app.boxes.panel.is_none(), "认出来了：不留框");
    app.open_models(Some("dev/sonnet-4"));
    app.models_listed(all());
    assert_eq!(
        switched(&mut sent),
        (vec!["dev/sonnet-4".into()], vec!["dev/sonnet-4".into()])
    );
}

#[test]
fn an_unclear_name_opens_the_box_with_it_in_the_search() {
    let (mut app, mut sent) = using_opus();
    app.open_models(Some("sonnet"));
    app.models_listed(all());
    assert_eq!(app.boxes.panel, Some(Panel::Models));
    let list = app.boxes.model_list.as_ref().unwrap();
    assert_eq!(list.query, "sonnet");
    assert_eq!(list.matches().len(), 2);
    assert_eq!(switched(&mut sent), (vec![], vec![]));
}

#[test]
fn a_refused_default_says_the_session_switched_but_the_default_was_not_saved() {
    let (mut app, _sent) = using_opus();
    app.core(Update::DefaultUnsaved {
        message: "配置是只读的。".into(),
    });
    let note = app.typing.notice.as_ref().map(|n| n.text.clone());
    assert_eq!(
        note.as_deref(),
        Some("已切换，但默认没有保存：配置是只读的")
    );
}

fn efforts() -> EffortList {
    EffortList {
        models: vec![Efforts {
            reference: "dev/opus-4".into(),
            name: "Opus 4".into(),
            levels: vec!["low".into(), "high".into()],
            current: None,
            key: String::new(),
        }],
        ..EffortList::default()
    }
}

#[test]
fn a_named_effort_is_set_for_this_session_without_a_box() {
    let (mut app, mut sent) = using_opus();
    app.open_effort(Some("HIGH"));
    drained(&mut sent);
    app.efforts_listed(efforts());
    let set: Vec<_> = drained(&mut sent)
        .into_iter()
        .filter_map(|c| match c {
            Command::SessionEffort(level) => Some(level),
            _ => None,
        })
        .collect();
    assert_eq!(
        set,
        vec![Some("high".to_string())],
        "只改这个会话（Enter 的做法不变）"
    );
    assert!(app.boxes.panel.is_none());
}

#[test]
fn an_unknown_effort_opens_the_box() {
    let (mut app, mut sent) = using_opus();
    app.open_effort(Some("ultra"));
    app.efforts_listed(efforts());
    assert!(matches!(app.boxes.panel, Some(Panel::Effort { .. })));
    assert!(
        !drained(&mut sent)
            .iter()
            .any(|c| matches!(c, Command::SessionEffort(_)))
    );
}
