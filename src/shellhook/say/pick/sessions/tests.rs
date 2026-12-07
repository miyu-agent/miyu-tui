//! `/sessions` 切过去的提示写的名字（`sessions.rs`）。

use super::switched_name;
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
