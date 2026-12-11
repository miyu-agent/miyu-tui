//! `/sessions` 切过去的提示写的名字（`sessions.rs`）。

use super::{pickable, switched_name};
use crate::core::SessionInfo;

fn session(title: Option<&str>, preview: Option<&str>) -> SessionInfo {
    SessionInfo {
        session: "20261207-aaaa-261b9f69".into(),
        title: title.map(Into::into),
        preview: preview.map(Into::into),
        ..SessionInfo::default()
    }
}

#[test]
fn the_switched_notice_names_the_session_as_the_list_does() {
    // 2026-12-07 验收：没起标题的会话，列表那一行写第一句话「你好」，切过去的提示原来写「#261b9f69」。
    let untitled = session(None, Some("你好"));
    assert_eq!(switched_name(&untitled), "你好");
    assert_eq!(untitled.name(), Some("你好"), "和列表那一行同一个来源");
    assert_eq!(
        switched_name(&session(Some("查缓存"), Some("你好"))),
        "查缓存"
    );
    assert_eq!(
        switched_name(&session(None, None)),
        "#261b9f69",
        "都没有的才写短编号"
    );
}

/// 核心 VL-1：列进来的场所会话只能看，往里说不了话，不能选来当终端会话。
#[test]
fn listed_venue_sessions_cannot_be_picked_as_the_terminal_session() {
    let voice = SessionInfo {
        listed_by: Some("voice-assistant".into()),
        ..session(Some("语音"), None)
    };
    let mine = session(Some("查缓存"), None);
    let ids: Vec<_> = pickable(&[voice, mine])
        .into_iter()
        .map(|s| s.title)
        .collect();
    assert_eq!(ids, [Some("查缓存".to_string())]);
}
