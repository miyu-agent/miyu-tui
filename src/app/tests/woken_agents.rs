//! 子代理状态行：报完了又被叫醒的子代理回到列表（`jobs/woken.rs`），按 `x` 停掉一行以后焦点落在哪（`jobs.rs`）。

use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
use tokio::sync::mpsc::UnboundedReceiver;

use crate::app::App;
use crate::app::test_support::app;
use crate::core::{Command, EndReason, JobEnd, JobReason, JobStart, Push, Update};
use crate::focus::Focus;
use crate::transcript::Link;

fn press(app: &mut App, code: KeyCode) {
    app.handle(Event::Key(KeyEvent::new(code, KeyModifiers::NONE)));
}

/// 子会话 `child` 推来的。
fn from(app: &mut App, child: &str, push: Push) {
    app.core(Update::Elsewhere {
        session: child.into(),
        update: Box::new(Update::Push(push)),
    });
}

/// 看着主会话 `m`，它派了子代理：`(任务, 名字, 子会话)`。
fn main_with(agents: &[(&str, &str, &str)]) -> (App, UnboundedReceiver<Command>) {
    let (mut app, sent) = app();
    app.talk.transcript.link = Link::Ready;
    app.talk.transcript.session = Some("m".into());
    for (job, title, child) in agents {
        let start = JobStart {
            call_id: String::new(),
            job: (*job).into(),
            agent: true,
            title: (*title).into(),
            session: Some((*child).into()),
            foreground: false,
            fork: false,
        };
        app.core(Update::Push(Push::JobStarted(start)));
    }
    (app, sent)
}

fn reported(job: &str) -> Push {
    Push::JobEnded(JobEnd {
        job: job.into(),
        reason: JobReason::Finished,
        exit_code: None,
        signal: None,
        duration_ms: None,
        text: "查完了".into(),
    })
}

fn listed(app: &App) -> Vec<(String, bool)> {
    app.talk
        .listed_agents()
        .iter()
        .map(|row| (row.job.title.clone(), row.job.running()))
        .collect()
}

#[test]
fn an_agent_woken_after_its_report_is_listed_running_until_that_turn_ends() {
    // 2026-12-07 实测：子代理报完，人切进它的会话说「继续」（或者别的会话给它留言、它的后台命令结束），核心不会在主会话那边
    // 再推「派出去了」：原来状态行里它一直写「完成」、用时不涨、按 x 停不掉。
    let (mut app, mut sent) = main_with(&[("j1", "查资料", "c1")]);
    from(&mut app, "c1", Push::TurnStarted(1, None));
    // 报完时它这一轮还没收尾：不算叫醒。
    app.core(Update::Push(reported("j1")));
    from(&mut app, "c1", Push::Clock(None));
    assert!(listed(&app).is_empty(), "报完了不列");
    from(&mut app, "c1", Push::TurnEnded(EndReason::Completed));
    assert!(listed(&app).is_empty());
    // 它的会话又开了一轮。
    from(&mut app, "c1", Push::TurnStarted(2, None));
    assert_eq!(
        listed(&app),
        [("查资料".to_string(), true)],
        "回到列表、在跑"
    );
    // 按 x：核心那边任务已经结束了，打断它的会话这一轮。
    while sent.try_recv().is_ok() {}
    app.typing.focus = Focus::Agent(1);
    press(&mut app, KeyCode::Char('x'));
    let commands: Vec<Command> = std::iter::from_fn(|| sent.try_recv().ok()).collect();
    assert!(
        matches!(commands.as_slice(), [Command::StopTurn(s)] if s == "c1"),
        "{commands:?}"
    );
    from(&mut app, "c1", Push::TurnEnded(EndReason::Interrupted));
    assert!(listed(&app).is_empty(), "那一轮结束了：照旧当报完");
    assert_eq!(
        app.talk.board.jobs[0].state,
        crate::jobs::JobState::Stopped,
        "停了写「已停止」"
    );
}

#[test]
fn stopping_a_row_that_goes_away_puts_the_focus_on_the_main_row() {
    // 2026-12-07：在主会话停掉一个子代理，那一行消失，焦点原来落到滑上来的那一行，再按一次 x 就停错了。
    let (mut app, mut sent) = main_with(&[("j1", "查资料", "c1"), ("j2", "写报告", "c2")]);
    app.typing.focus = Focus::Agent(1);
    press(&mut app, KeyCode::Char('x'));
    let stops: Vec<String> = std::iter::from_fn(|| sent.try_recv().ok())
        .filter_map(|c| match c {
            Command::Stop { job, .. } => Some(job),
            _ => None,
        })
        .collect();
    assert_eq!(stops, ["j1"]);
    assert_eq!(app.typing.focus, Focus::Agent(0), "回主会话那一行");
    app.core(Update::Push(reported("j1")));
    press(&mut app, KeyCode::Char('x'));
    assert!(
        std::iter::from_fn(|| sent.try_recv().ok()).all(|c| !matches!(c, Command::Stop { .. })),
        "在主会话那一行再按 x 不停别的"
    );
    assert_eq!(app.typing.focus, Focus::Agent(0), "主会话那一行按 x 不管");
    assert!(app.typing.input.editor.is_empty(), "x 不落进输入框");
}

#[test]
fn stopping_the_agent_being_viewed_keeps_the_focus_on_it() {
    // 正在看它的那一行停了照旧留着写「已停止」：焦点照旧停在它上面。
    let (mut app, _sent) = main_with(&[("j1", "查资料", "c1"), ("j2", "写报告", "c2")]);
    app.typing.focus = Focus::Agent(1);
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.talk.viewing(), Some("c1"));
    press(&mut app, KeyCode::Char('x'));
    assert_eq!(app.typing.focus, Focus::Agent(1));
}
