//! 转圈的帧是空表时画转圈的三处不越界（2026-11-28 审计第三批 MT-32）：读主题时空表已经换成默认主题的帧
//! （`config/themed.rs`），这里守着三处取帧的写法本身，帧照样为空也不 panic。

use crate::transcript::{Entry, Kind, Shell};
use crate::ui::test_support::Fixture;

fn without_frames() -> Fixture {
    let mut f = Fixture::new();
    f.config.timeline.spinner.clear();
    f
}

#[test]
fn a_running_step_without_spinner_frames_draws_an_empty_frame() {
    let f = without_frames();
    let mut ctx = f.ctx();
    ctx.frame = 7;
    assert_eq!(crate::ui::timeline::spinner(&ctx).content, " ");
}

#[test]
fn a_running_shell_command_without_spinner_frames_still_says_it_runs() {
    let f = without_frames();
    let mut ctx = f.ctx();
    ctx.frame = 7;
    let entry = Entry::new(1, Kind::User, "sleep 1".into());
    let rows = crate::ui::shell_rows::rows(&entry, &Shell::default(), &ctx);
    let running = &f.config.text.shell.running;
    assert!(
        rows.iter()
            .any(|r| r.line.to_string().contains(running.as_str())),
        "{:?}",
        rows.iter().map(|r| r.line.to_string()).collect::<Vec<_>>()
    );
}

#[test]
fn a_busy_recent_session_without_spinner_frames_gets_an_empty_mark() {
    let f = without_frames();
    let busy = crate::ui::recent::Status {
        busy: true,
        ..Default::default()
    };
    assert_eq!(crate::ui::recent::mark(&busy, 7, &f.config).0, "");
}
