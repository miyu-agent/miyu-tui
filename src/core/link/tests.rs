use super::*;
use crate::core::Command;

#[test]
fn only_the_next_slash_command_subscribes_once_after_dream_was_asked() {
    let mut link = Link::default();
    assert!(
        !link.follows_dream(&Command::Slash("/dream".into())),
        "没打 /dream 不订阅"
    );
    link.dream_next = true;
    // 别的命令不算，记着的留给那一条斜杠命令。
    assert!(!link.follows_dream(&Command::Recap));
    assert!(link.follows_dream(&Command::Slash("/dream".into())));
    assert!(
        !link.follows_dream(&Command::Slash("/dream".into())),
        "问过就不再记"
    );
}

/// 内存审计 M-5：写不进盘、核心停了会话，掉队重订被拒成 `session_stopped`。记下它，下一句话成了（核心重新载入了）以后交回来
/// 重新订阅一次；别的原因不记，别的会话不交，交过不再交。
#[test]
fn a_stopped_session_is_subscribed_again_after_the_next_sentence() {
    let mut link = Link {
        main: Some("s1".into()),
        ..Link::default()
    };
    link.refused_subscribe("s1", Some("session_broken"));
    assert!(link.stopped_here().is_empty(), "别的原因不记");
    link.refused_subscribe("s1", Some("session_stopped"));
    link.refused_subscribe("s2", Some("session_stopped"));
    assert_eq!(link.stopped_here(), ["s1"], "只交命令对着的会话");
    assert!(link.stopped_here().is_empty(), "交过不再交");
    link.forget("s2");
    link.main = Some("s2".into());
    assert!(link.stopped_here().is_empty(), "不再订阅的忘掉");
}
