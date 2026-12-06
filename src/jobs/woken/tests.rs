//! 报完了又被叫醒的子代理照它的会话的忙闲认（`woken.rs`）。

use std::time::{Duration, Instant};

use crate::core::{JobEnd, JobReason, JobStart};
use crate::jobs::{Board, JobState};

fn at(t0: Instant, secs: u64) -> Instant {
    t0 + Duration::from_secs(secs)
}

/// 主会话派了一个子代理（子会话 `c1`），`t0` 派出去，第 10 秒报完。
fn reported(t0: Instant) -> Board {
    let mut board = Board::default();
    let start = JobStart {
        call_id: String::new(),
        job: "j1".into(),
        agent: true,
        title: "查资料".into(),
        session: Some("c1".into()),
        foreground: false,
        fork: false,
    };
    board.start(&start, None, t0);
    let end = JobEnd {
        job: "j1".into(),
        reason: JobReason::Finished,
        exit_code: None,
        signal: None,
        duration_ms: Some(10_000),
        text: "查完了".into(),
    };
    board.end(&end, at(t0, 10));
    board
}

#[test]
fn a_reported_agent_whose_session_runs_again_is_listed_until_that_turn_ends() {
    // 2026-12-07 实测：报完以后它的会话又开了一轮（人切进去说「继续」），状态行里一直写「完成」、用时不涨、按 x 停不掉。
    let t0 = Instant::now();
    let mut board = reported(t0);
    assert!(board.listed(None).is_empty(), "报完了：不列");
    board
        .agent_mut("c1")
        .unwrap()
        .follow(Some(at(t0, 30)), at(t0, 30));
    assert_eq!(board.listed(None).len(), 1, "又开了一轮：列出来");
    assert_eq!(board.agents().len(), 1, "在跑：派它的会话的（+N）算上它");
    let job = &board.jobs[0];
    assert!(job.running() && job.woke.is_some());
    assert!(
        job.elapsed(at(t0, 40)) > job.elapsed(at(t0, 35)),
        "用时在涨"
    );
    board.agent_mut("c1").unwrap().follow(None, at(t0, 50));
    assert!(board.listed(None).is_empty(), "那一轮结束了：照旧当报完");
    let job = &board.jobs[0];
    assert_eq!(job.state, JobState::Done, "结局照报完时的");
    assert_eq!(
        job.elapsed(at(t0, 99)),
        Duration::from_secs(50),
        "用时停在结束的那一刻"
    );
    assert!(job.woke.is_none());
}

#[test]
fn the_turn_still_running_when_the_report_came_does_not_wake_it() {
    // 回报和那一轮的收尾谁先到都有可能：报完时还没收尾的那一轮不算叫醒。
    let t0 = Instant::now();
    let mut board = reported(t0);
    board
        .agent_mut("c1")
        .unwrap()
        .follow(Some(at(t0, 1)), at(t0, 11));
    assert!(board.listed(None).is_empty());
    assert_eq!(board.jobs[0].state, JobState::Done);
}

#[test]
fn stopping_a_woken_agent_interrupts_its_session_and_ends_as_stopped() {
    let t0 = Instant::now();
    let mut board = reported(t0);
    let job = board.agent_mut("c1").unwrap();
    assert_eq!(job.halt_woken(), None, "没叫醒的照旧 job.stop");
    job.follow(Some(at(t0, 30)), at(t0, 30));
    assert_eq!(
        job.halt_woken().as_deref(),
        Some("c1"),
        "打断它的会话这一轮"
    );
    job.follow(None, at(t0, 31));
    assert_eq!(job.state, JobState::Stopped, "停了写「已停止」");
}

#[test]
fn a_message_from_its_parent_goes_by_the_cores_report_again() {
    // 父会话给它留了言（`job.messaged`）：核心那边又欠一份回报，照回报认，不照这一轮收尾。
    let t0 = Instant::now();
    let mut board = reported(t0);
    board
        .agent_mut("c1")
        .unwrap()
        .follow(Some(at(t0, 30)), at(t0, 30));
    board.messaged("j1");
    let job = board.agent_mut("c1").unwrap();
    assert!(job.woke.is_none());
    job.follow(None, at(t0, 40));
    assert!(job.running(), "等回报");
}
