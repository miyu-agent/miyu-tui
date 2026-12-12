//! 这个会话自己定的思考强度（核心 SM-1，`app/effort.rs`）：底栏照它，`model.list` 回来不拿配置的那一档盖掉；框里标它。

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use serde_json::json;

use super::app;
use crate::core::{Command, Current, EffortList, Update};

fn list() -> EffortList {
    EffortList::read(&json!({
        "uses": {"chat": "dev/alpha"},
        "providers": [{"id": "dev", "models": [
            {"model": "alpha", "ref": "dev/alpha", "facts": {
                "reasoning": {"value": ["off", "low", "high"]},
                "effort": {"value": "high", "from": "system", "key": "providers.dev.models.alpha.effort"}}}]}]}))
}

#[test]
fn the_sessions_own_effort_is_not_covered_by_the_configured_one() {
    let (mut app, _sent) = app();
    let current = Current {
        endpoint: Some("dev".into()),
        model: Some("alpha".into()),
        reference: "dev/alpha".into(),
        effort: Some("low".into()),
        effort_own: true,
    };
    app.talk
        .transcript
        .update(Update::CurrentModel(current), &app.config.text);
    app.efforts_listed(list());
    assert_eq!(
        app.talk.transcript.effort(),
        Some("low"),
        "会话自己定的照它"
    );
    // 回到跟随设置：底栏照配置的那一档。
    app.effort_set(None);
    app.efforts_listed(list());
    assert_eq!(app.talk.transcript.effort(), Some("high"));
}

#[test]
fn enter_sets_model_default_effort_while_s_and_follow_row_only_affect_session() {
    let (mut app, mut sent) = app();
    let drain = |rx: &mut tokio::sync::mpsc::UnboundedReceiver<Command>| -> Vec<Command> {
        std::iter::from_fn(|| rx.try_recv().ok()).collect()
    };

    // 按 Enter 选第 2 行（low）：切当前会话且写入该模型默认。
    app.open_effort(None);
    app.efforts_listed(list());
    let _ = drain(&mut sent);
    app.effort_key(2, KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    let cmds = drain(&mut sent);
    assert!(
        cmds.iter()
            .any(|c| matches!(c, Command::SessionEffort(Some(l)) if l == "low")),
        "Enter 应切换当前会话思考强度：{cmds:?}"
    );
    assert!(
        cmds.iter().any(|c| matches!(
            c,
            Command::SetDefault { key, value }
                if key == "providers.dev.models.alpha.effort" && value == "low"
        )),
        "Enter 应写入模型默认思考强度：{cmds:?}"
    );

    // 按 s 选第 3 行（high）：只切当前会话，不写默认。
    app.open_effort(None);
    app.efforts_listed(list());
    let _ = drain(&mut sent);
    app.effort_key(3, KeyEvent::new(KeyCode::Char('s'), KeyModifiers::NONE));
    let cmds = drain(&mut sent);
    assert!(
        cmds.iter()
            .any(|c| matches!(c, Command::SessionEffort(Some(l)) if l == "high")),
        "s 应切换当前会话思考强度：{cmds:?}"
    );
    assert!(
        !cmds.iter().any(|c| matches!(c, Command::SetDefault { .. })),
        "s 不应写入模型默认：{cmds:?}"
    );

    // 按 Enter 选第 0 行（跟随设置）：只清会话覆盖，不写模型默认。
    app.effort_set(Some("low".into()));
    app.open_effort(None);
    app.efforts_listed(list());
    let _ = drain(&mut sent);
    app.effort_key(0, KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    let cmds = drain(&mut sent);
    assert!(
        cmds.iter()
            .any(|c| matches!(c, Command::SessionEffort(None))),
        "第 0 行应清除会话思考强度覆盖：{cmds:?}"
    );
    assert!(
        !cmds.iter().any(|c| matches!(c, Command::SetDefault { .. })),
        "第 0 行不应改写模型默认：{cmds:?}"
    );
}
