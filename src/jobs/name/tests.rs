//! 子代理叫什么（`name.rs`，照网页 `lib/jobs.js` 的 `agentName`）。

use std::time::Instant;

use super::{AgentName, agent_name, is_placeholder};
use crate::core::JobStart;
use crate::jobs::Board;

fn start(board: &mut Board, job: &str, agent: bool, title: &str) {
    let start = JobStart {
        call_id: String::new(),
        job: job.into(),
        agent,
        title: title.into(),
        session: agent.then(|| format!("s-{job}")),
        foreground: false,
        fork: false,
    };
    board.start(&start, None, Instant::now());
}

#[test]
fn a_titled_agent_keeps_its_whole_title() {
    // 整句话的标题照常写：去掉两头空白，不截（截不截由画的一方定）。
    let long = "  查一下旧版缓存为什么命中率掉了，顺便把三个供应商的报价都对一遍  ";
    assert_eq!(
        agent_name(long, "j3", Some("s3"), 2),
        AgentName::Titled(long.trim())
    );
    assert_eq!(
        agent_name("查资料", "j3", None, 2).text("子代理 {n}"),
        "查资料"
    );
}

#[test]
fn placeholders_are_written_as_the_nth_agent() {
    let uuid = "01a2477c-5ca7-4e3b-9a1d-0f2e3d4c5b6a";
    for title in [
        "",
        "   ",
        "j17",
        "j2.1",
        "j10",
        uuid,
        "01a2477c-5ca7…",
        "01a2477c…",
        "01a2477c5ca74e3b9a1d0f2e",
    ] {
        assert!(is_placeholder(title, "j9", None), "{title:?}");
        assert_eq!(
            agent_name(title, "j9", None, 17).text("子代理 {n}"),
            "子代理 17",
            "{title:?}"
        );
    }
    assert!(
        is_placeholder("s-own", "j9", Some("s-own")),
        "就是它的会话编号"
    );
    for title in [
        "j",
        "jobs",
        "j2a",
        "查 j17",
        "cafe",
        "01a2477c-",
        "deadbeefcafe",
    ] {
        assert!(!is_placeholder(title, "j9", Some("s-own")), "{title:?}");
    }
}

#[test]
fn n_counts_agents_among_siblings_in_dispatch_order() {
    // 同一个会话的任务表里照派出去的先后数，后台命令不算；任务编号照编号比（`j10` 在 `j9` 后面）。
    let mut board = Board::default();
    start(&mut board, "j1", false, "cargo test");
    start(&mut board, "j2", true, "");
    start(&mut board, "j3", false, "ls");
    start(&mut board, "j9", true, "查资料");
    start(&mut board, "j10", true, "j10");
    let names: Vec<String> = board
        .jobs
        .iter()
        .filter(|j| j.kind == crate::jobs::JobKind::Agent)
        .map(|j| board.agent_name(j).text("子代理 {n}"))
        .collect();
    assert_eq!(names, ["子代理 1", "查资料", "子代理 3"]);
    assert_eq!(board.agent_nth("j10"), 3);
    assert_eq!(
        board.agent_named("s-j2"),
        Some(AgentName::Nth(1)),
        "照子会话找"
    );
    assert_eq!(board.agent_named("s-other"), None, "不是这张表里的");
}

#[test]
fn venue_branches_without_job_ids_count_by_arrival() {
    // 场所的并行支线：编号是会话编号，照进任务表的先后。
    let mut board = Board::default();
    let a = "0b1c2d3e-0000-4000-8000-000000000001";
    let b = "0b1c2d3e-0000-4000-8000-000000000002";
    start(&mut board, b, true, b);
    start(&mut board, a, true, "");
    assert_eq!(board.agent_nth(b), 1);
    assert_eq!(board.agent_nth(a), 2);
    assert_eq!(board.agent_nth("j99"), 3, "不在表里的排在最后");
}
