//! 旧日志里长期目标自己开的一轮（蓝图 `tui.md`「长期目标」，核心 GOAL-RM）：开它的那句不照原文画，画成暗色一行，归到它开的那一轮。

use super::apply;
use crate::core::{EndReason, Push};
use crate::transcript::{Kind, Transcript};

/// 那句是 30 号，这一轮是 31 号。
fn opened() -> Transcript {
    let mut t = Transcript::default();
    apply(
        &mut t,
        vec![
            Push::Continued { seq: 30 },
            Push::TurnStarted(31, Some(30)),
            Push::TurnEnded(EndReason::Completed),
        ],
    );
    t
}

#[test]
fn an_old_goal_round_is_one_line_in_that_round() {
    let t = opened();
    let line = t
        .entries
        .iter()
        .find(|e| e.seq == Some(30))
        .expect("画了一行");
    assert_eq!(
        (line.kind.clone(), line.text.as_str(), line.turn),
        (Kind::Note, "● 自动继续的一轮", Some(31))
    );
    assert!(
        t.entries.iter().all(|e| e.kind != Kind::User),
        "不当你说的话画"
    );
    assert!(t.last_said().is_none(), "不是你说的话开的那一轮不能重做");
}

#[test]
fn undoing_the_round_takes_its_line_along() {
    let mut t = opened();
    apply(&mut t, vec![Push::Reverted(vec![31].into())]);
    let line = t.entries.iter().find(|e| e.seq == Some(30)).unwrap();
    assert!(line.hidden);
}
