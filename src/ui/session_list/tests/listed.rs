//! 列进来的场所会话（核心 VL-1，「会话列表」第 1 条子条）：标题后面那一格写组名，没给组名的写包编号。

use super::{Config, SessionList, info, lines, sessions_only};

#[test]
fn listed_venue_sessions_carry_their_group_name() {
    let config = Config::builtin().unwrap();
    let mut list = SessionList::default();
    let listed = |id: &str, by: &str| crate::core::SessionInfo {
        listed_by: Some(by.into()),
        ..info(id, Some("今天天气"), "~/src/miyu")
    };
    list.replace(vec![
        listed("voice:private:owner", "voice-assistant"),
        listed("chat:group:1", "chat-bridge"),
        info("0000-bbbbbbbb", Some("写代码"), "~/src/miyu"),
    ]);
    list.groups
        .insert("voice-assistant".into(), "语音助手".into());
    let marks = super::super::Marks::default();
    let (_, rows, map) = lines(&list, marks, "~/src/miyu", &config, 120, 20, 0);
    let rows: Vec<String> = sessions_only(rows, &map)
        .iter()
        .map(ToString::to_string)
        .collect();
    assert!(rows[0].contains("语音助手"), "{rows:#?}");
    assert!(
        rows[1].contains("chat-bridge"),
        "没给组名的写包编号：{rows:#?}"
    );
    assert!(
        !rows[2].contains("语音助手") && !rows[2].contains("chat-bridge"),
        "本机会话那一格空着：{rows:#?}"
    );
}
