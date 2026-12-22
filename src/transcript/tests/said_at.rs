//! 你说的话记下什么时候说的（`/jump` 的列表右边写它，蓝图「跳到说过的话」第 1 条）。

use super::apply;
use crate::core::Push;
use crate::transcript::{Kind, Transcript};

#[test]
fn a_replayed_line_you_said_keeps_the_time_of_its_event() {
    let at: jiff::Timestamp = "2026-10-16T08:00:00Z".parse().unwrap();
    let mut t = Transcript::default();
    apply(
        &mut t,
        vec![
            Push::Clock(Some(at)),
            Push::Said {
                seq: 3,
                text: "老会话里的一句".into(),
                attached: Vec::new(),
            },
            Push::Clock(None),
        ],
    );
    let said = t.entries.iter().find(|e| e.kind == Kind::User).unwrap();
    assert_eq!(said.at, Some(at));
}

#[test]
fn a_replayed_line_you_just_sent_is_the_one_already_shown_not_a_second_copy() {
    // 发了一句、界面画上了，核心推 `resync`（转换存档时，核心 ARC-2），重订补读到的就是这一句：只配序号、不另画一遍；
    // 别的话照旧画（2026-12-22 试打包时重了两遍）。
    let mut t = Transcript::default();
    t.user("第二项开始吧".into(), Vec::new());
    let said = |seq: u64, text: &str| Push::Said {
        seq,
        text: text.into(),
        attached: Vec::new(),
    };
    apply(
        &mut t,
        vec![said(5, "第二项开始吧"), said(7, "别的头说的一句")],
    );
    let users: Vec<_> = t
        .entries
        .iter()
        .filter(|e| e.kind == Kind::User)
        .map(|e| (e.text.as_str(), e.seq))
        .collect();
    assert_eq!(
        users,
        [("第二项开始吧", Some(5)), ("别的头说的一句", Some(7))]
    );
}
