//! 只撤你最近说的一句（核心 UN-2，蓝图 `tui.md`「正文」第 5 条）：回合进行中又说过、AI 听到了的，撤销只藏那一句和 AI 听到
//! 以后的，开头那句和前面做过的留着；恢复只放回那一次藏的；撤销说明、放回输入框的字是那一句。

use super::apply;
use crate::config::Config;
use crate::core::{Block, EndReason, Push, Report, Span, Update};
use crate::transcript::{Kind, Transcript};

/// 她说一段话（第 `index` 块）。
fn says(index: u64, text: &str) -> Vec<Push> {
    vec![
        Push::BlockStart {
            index,
            block: Block::Text,
        },
        Push::Delta {
            index,
            text: text.into(),
        },
        Push::BlockEnd(index),
    ]
}

/// 第 7 轮：你说「开头那句」（序号 1），她答「先看看」；回答时你又说「补一句」（序号 5），她听到了（序号 6 的请求起），
/// 答「听到了」。
fn mid_turn() -> Transcript {
    let mut t = Transcript::default();
    t.user("开头那句".into(), Vec::new());
    apply(
        &mut t,
        vec![Push::UserMessage(1), Push::TurnStarted(7, Some(1))],
    );
    apply(&mut t, says(0, "先看看"));
    t.user("补一句".into(), Vec::new());
    apply(&mut t, vec![Push::UserMessage(5), Push::Heard(5)]);
    apply(&mut t, says(1, "听到了"));
    apply(&mut t, vec![Push::TurnEnded(EndReason::Completed)]);
    t
}

fn point() -> Span {
    Span {
        turns: vec![7],
        from: Some(6),
        messages: vec![5],
    }
}

/// 看得见的条目的字（时间线那一条没有字的不算）；一轮的收尾行写成「收尾」。
fn shown(t: &Transcript) -> Vec<String> {
    t.entries
        .iter()
        .filter(|e| !e.hidden && (!e.text.is_empty() || e.kind == Kind::Done))
        .map(|e| match e.kind {
            Kind::Done => "收尾".to_string(),
            _ => e.text.clone(),
        })
        .collect()
}

#[test]
fn undoing_a_mid_turn_sentence_hides_only_it_and_what_came_after() {
    let mut t = mid_turn();
    let all = ["开头那句", "先看看", "补一句", "听到了", "收尾"];
    assert_eq!(shown(&t), all);
    apply(&mut t, vec![Push::Reverted(point())]);
    // 收尾也跟着撤（核心：AI 听到以后的回答、工具调用、收尾、压缩）。
    assert_eq!(
        shown(&t),
        ["开头那句", "先看看"],
        "开头那句和前面做过的留着"
    );
    apply(&mut t, vec![Push::Unreverted(point())]);
    assert_eq!(shown(&t), all, "恢复只放回那一次藏的");
    // 接着再撤整轮：照轮藏。
    apply(
        &mut t,
        vec![Push::Reverted(point()), Push::Reverted(vec![7].into())],
    );
    assert!(shown(&t).is_empty(), "{:?}", shown(&t));
}

#[test]
fn the_undo_line_and_the_input_get_the_undone_sentence() {
    let texts = Config::builtin().unwrap().text;
    let mut t = mid_turn();
    apply(&mut t, vec![Push::Reverted(point())]);
    let report = Report {
        turns: 1,
        said: Some("补一句".into()),
        ..Default::default()
    };
    t.update(
        Update::Undone {
            restore: false,
            report,
        },
        &texts,
    );
    let undo = t.entries.last().unwrap();
    assert_eq!(undo.kind, Kind::Undo);
    assert_eq!(undo.text, "补一句");
    // 补发来的撤销没有回应：照条目找那一句。
    let mut replayed = mid_turn();
    apply(&mut replayed, vec![Push::Reverted(point()), Push::UndoLine]);
    assert_eq!(replayed.entries.last().unwrap().text, "补一句");
}

#[test]
fn only_whole_turns_count_as_undone_for_older_pages() {
    assert_eq!(point().whole(), [] as [u64; 0], "只撤一句的那一轮不算整轮");
    let span = Span {
        turns: vec![7, 9],
        from: Some(6),
        messages: vec![5],
    };
    assert_eq!(span.whole(), [9]);
    assert_eq!(Span::from(vec![7, 9]).whole(), [7, 9]);
}

#[test]
fn redo_targets_the_last_sentence_and_hides_from_it() {
    let mut t = mid_turn();
    assert_eq!(t.last_said().map(|e| e.text.as_str()), Some("补一句"));
    let hid = t.hide_last_said().unwrap();
    assert_eq!(shown(&t), ["开头那句", "先看看"], "重做只先藏那一截");
    t.show_span(&hid);
    assert_eq!(shown(&t).len(), 5, "拒了的显示回来");
}

#[test]
fn the_span_reads_from_and_messages_and_whole_turns_leave_them_out() {
    let body = serde_json::json!({"turns": [7], "from": 6, "messages": [5]});
    assert_eq!(Span::read(&body), point());
    let whole = serde_json::json!({"turns": [7, 9]});
    assert_eq!(
        Span::read(&whole),
        Span::from(vec![7, 9]),
        "撤整轮的和以前一样"
    );
}
