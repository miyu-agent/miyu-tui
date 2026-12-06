use std::collections::HashMap;
use std::time::Instant;

use super::{Row, path_to, rows};
use crate::core::{JobEnd, JobReason, JobStart};
use crate::jobs::Board;

/// 一份任务表：照给的先后派出去 `(任务, 名字, 子会话)`。
fn board(agents: &[(&str, &str, &str)]) -> Board {
    let mut board = Board::default();
    for (job, title, session) in agents {
        let start = JobStart {
            call_id: String::new(),
            job: (*job).into(),
            agent: true,
            title: (*title).into(),
            session: Some((*session).into()),
            foreground: false,
            fork: false,
        };
        board.start(&start, None, Instant::now());
    }
    board
}

/// 主会话 m 派了团建队长（a）、另一个（b）；a 派了订餐（a1）、b 派了两个（b1、b2）；a1 又派了查菜单（a1x）。
fn family() -> HashMap<&'static str, Board> {
    HashMap::from([
        (
            "m",
            board(&[("j1", "团建队长", "a"), ("j2", "另一个", "b")]),
        ),
        ("a", board(&[("j1", "订餐", "a1")])),
        (
            "b",
            board(&[("j1", "写报告", "b1"), ("j2", "查资料", "b2")]),
        ),
        ("a1", board(&[("j1", "查菜单", "a1x")])),
    ])
}

fn shown(rows: &[Row]) -> Vec<String> {
    rows.iter()
        .map(|r| {
            let open = if r.open { " 开" } else { "" };
            format!("{}{}@{}{open}", "  ".repeat(r.depth), r.job.title, r.owner)
        })
        .collect()
}

fn listed(path: &[&str]) -> Vec<String> {
    let boards = family();
    let path: Vec<String> = path.iter().map(|s| (*s).to_string()).collect();
    let lookup = |s: &str| boards.get(s);
    shown(&rows("m", &path, &lookup))
}

#[test]
fn on_the_main_session_only_its_own_agents_are_listed() {
    assert_eq!(listed(&[]), ["团建队长@m", "另一个@m"]);
}

#[test]
fn entering_an_agent_opens_its_branch_under_it() {
    // 2026-12-06 主人：切进有子代理的子代理以后看不到它派的——切进去的那一个，它派的挂在它底下。
    assert_eq!(listed(&["a"]), ["团建队长@m 开", "  订餐@a", "另一个@m"]);
    assert_eq!(
        listed(&["b"]),
        ["团建队长@m", "另一个@m 开", "  写报告@b", "  查资料@b"]
    );
}

#[test]
fn entering_a_grandchild_opens_the_whole_way_down_to_it() {
    // 同上：切进孙辈以后看不到父辈——从主会话到它这一路都展开，路外的照旧收着。
    assert_eq!(
        listed(&["a", "a1"]),
        ["团建队长@m 开", "  订餐@a 开", "    查菜单@a1", "另一个@m"]
    );
}

#[test]
fn an_ended_agent_on_the_way_stays_listed_and_others_ended_do_not() {
    let mut boards = family();
    let end = |job: &str| JobEnd {
        job: job.into(),
        reason: JobReason::Finished,
        exit_code: None,
        signal: None,
        duration_ms: Some(1000),
        text: "好了".into(),
    };
    let now = Instant::now();
    boards.get_mut("a").unwrap().end(&end("j1"), now);
    boards.get_mut("m").unwrap().end(&end("j2"), now);
    let lookup = |s: &str| boards.get(s);
    let path = vec!["a".to_string(), "a1".to_string()];
    assert_eq!(
        shown(&rows("m", &path, &lookup)),
        ["团建队长@m 开", "  订餐@a 开", "    查菜单@a1"],
        "报完了的订餐在这一路上留着；报完了的「另一个」不在路上，不列"
    );
}

#[test]
fn the_way_down_is_found_from_who_sent_whom() {
    let parents = HashMap::from([("a", "m"), ("a1", "a"), ("a1x", "a1")]);
    let parent = |s: &str| parents.get(s).map(|p| (*p).to_string());
    assert_eq!(path_to("m", "a1x", &parent), ["a", "a1", "a1x"]);
    assert_eq!(path_to("m", "a", &parent), ["a"]);
    assert_eq!(path_to("m", "zzz", &parent), ["zzz"], "认不出的只有它自己");
}
