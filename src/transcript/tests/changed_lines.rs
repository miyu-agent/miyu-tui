//! 编辑、写入成了，工具结果到的那一刻就把加减几行记在那一步上（2026-11-28 审计第一批第 5 条）：之后侧边栏、「文件修改」
//! 每帧照记下的数，不再照参数重比；没成的不记。

use super::*;
use crate::core::ToolStatus;

/// 调一次 `edit`（调用编号 `call`），参数是 `args`，收全了、还没结果。
fn called(t: &mut Transcript, call: &str, args: &str) {
    apply(
        t,
        vec![
            Push::TurnStarted(1, None),
            Push::BlockStart {
                index: 0,
                block: Block::ToolCall("edit".into()),
            },
            Push::Delta {
                index: 0,
                text: args.into(),
            },
            Push::BlockEnd(0),
            Push::Calls(vec![call.into()]),
        ],
    );
}

/// `call` 的结果到了。
fn answered(t: &mut Transcript, call: &str, status: ToolStatus) {
    apply(
        t,
        vec![Push::ToolResult {
            call_id: call.into(),
            status,
            text: String::new(),
            said: None,
            display: Default::default(),
            sent: 0,
            detail: None,
        }],
    );
}

#[test]
fn a_successful_edit_is_counted_when_its_result_arrives() {
    let mut t = Transcript::default();
    let args =
        r#"{"file_path":"/w/记账.rs","edits":[{"old_string":"甲\n","new_string":"乙\n丙\n"}]}"#;
    let before = crate::diff::compared();
    called(&mut t, "c1", args);
    assert_eq!(crate::diff::compared(), before, "还没结果的不比");
    answered(&mut t, "c1", ToolStatus::Ok);
    assert_eq!(crate::diff::compared() - before, 1, "结果到了比一次");
    let timeline = crate::config::Config::builtin().unwrap().timeline;
    let counted = crate::diff::compared();
    let files = crate::changes::of(&t, &timeline);
    assert_eq!((files[0].added, files[0].removed), (2, 1));
    assert_eq!(crate::diff::compared(), counted, "侧边栏照记下的数，不再比");
}

#[test]
fn a_failed_edit_is_not_counted() {
    let mut t = Transcript::default();
    let args = r#"{"file_path":"/w/没成.rs","edits":[{"old_string":"丁\n","new_string":"戊\n"}]}"#;
    let before = crate::diff::compared();
    called(&mut t, "c2", args);
    answered(&mut t, "c2", ToolStatus::Error);
    assert_eq!(crate::diff::compared(), before, "出错的不比");
}
