use serde_json::json;

use super::{Opened, changing, settled};
use crate::core::awaiting::Awaiting;
use crate::core::link::Link;
use crate::core::update::Update;

fn refused(data: serde_json::Value) -> serde_json::Value {
    json!({"code": -32000, "message": "prefix changing", "data": data})
}

#[test]
fn a_prefix_change_on_a_turn_is_asked_with_its_files() {
    let link = Link::default();
    let error = refused(json!({"reason": "prefix_changing",
        "files": ["root/personas/alpha/prompts/persona.md"], "more": 2}));
    let Some(Update::PrefixChanging {
        files,
        more,
        command,
    }) = changing(&error, Some(&Awaiting::Send), &link)
    else {
        panic!("开轮的要问");
    };
    assert_eq!(files, ["root/personas/alpha/prompts/persona.md"]);
    assert_eq!((more, command), (2, None));
    assert!(
        changing(&error, Some(&Awaiting::Recap), &link).is_none(),
        "不开轮的不问"
    );
    let other = refused(json!({"reason": "turn_running"}));
    assert!(changing(&other, Some(&Awaiting::Send), &link).is_none());
}

#[test]
fn a_turn_opening_command_hands_back_its_text_for_cancel() {
    let link = Link {
        opened: Some(Opened {
            method: "command.run",
            params: json!({"session": "s", "text": "/review"}),
            kind: Awaiting::Slash,
            id: String::new(),
        }),
        ..Link::default()
    };
    let error = refused(json!({"reason": "prefix_changing", "files": []}));
    let Some(Update::PrefixChanging { command, more, .. }) =
        changing(&error, Some(&Awaiting::Slash), &link)
    else {
        panic!("要问");
    };
    assert_eq!((command.as_deref(), more), (Some("/review"), 0));
}

#[test]
fn a_plain_message_hands_back_no_command() {
    // 说的话也带 `text`：取消照「没发出去」放回框里，不当成命令。
    let link = Link {
        opened: Some(Opened {
            method: "session.send",
            params: json!({"session": "s", "text": "你好"}),
            kind: Awaiting::Send,
            id: String::new(),
        }),
        ..Link::default()
    };
    let error = refused(json!({"reason": "prefix_changing", "files": []}));
    let Some(Update::PrefixChanging { command, .. }) =
        changing(&error, Some(&Awaiting::Send), &link)
    else {
        panic!("要问");
    };
    assert_eq!(command, None);
}

#[test]
fn the_recorded_request_is_let_go_once_it_is_answered() {
    // 记着的那一条（拼好的参数里有整段话）回应到了就放掉；回的是「前缀要变」的留着，人选了照它再发；别的回应不碰它。
    let opened = |id: &str| Opened {
        method: "session.send",
        params: json!({"session": "s", "text": "很长的一段"}),
        kind: Awaiting::Send,
        id: id.to_string(),
    };
    let mut link = Link {
        opened: Some(opened("t-1")),
        ..Link::default()
    };
    settled(
        &mut link,
        &json!({"jsonrpc": "2.0", "id": "t-0", "result": {}}),
    );
    settled(
        &mut link,
        &json!({"jsonrpc": "2.0", "method": "event", "params": {}}),
    );
    assert!(link.opened.is_some(), "别的回应、推送不碰");
    let changing = refused(json!({"reason": "prefix_changing", "files": []}));
    settled(
        &mut link,
        &json!({"jsonrpc": "2.0", "id": "t-1", "error": changing}),
    );
    assert!(link.opened.is_some(), "要问的留着");
    settled(
        &mut link,
        &json!({"jsonrpc": "2.0", "id": "t-1", "result": {"seq": 3}}),
    );
    assert!(link.opened.is_none(), "成了的放掉");
    link.opened = Some(opened("t-2"));
    let busy = refused(json!({"reason": "turn_running"}));
    settled(
        &mut link,
        &json!({"jsonrpc": "2.0", "id": "t-2", "error": busy}),
    );
    assert!(link.opened.is_none(), "别的拒绝也放掉");
}
