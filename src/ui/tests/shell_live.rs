//! 人用 `!` 打的命令跑着时（2026-12-06 主人：「`!` 运行命令要有一块持续刷新的输出预览」）：命令下面露出到这时为止输出的最后几行，
//! 洗过（颜色、回车覆盖的进度条），末尾照旧转圈；跑完照 `shell.ran` 画，读到的那一份不再露。

use crate::core::{JobOutput, ShellRan};
use crate::transcript::{Entry, Kind, Shell};
use crate::ui::test_support::Fixture;

fn texts(rows: &[crate::ui::rows::Row]) -> Vec<String> {
    rows.iter().map(|r| r.line.to_string()).collect()
}

#[test]
fn a_running_command_shows_the_last_lines_of_its_output_above_the_spinner() {
    let f = Fixture::new();
    let ctx = f.ctx();
    let entry = Entry::new(1, Kind::User, "make".into());
    let keep = f.config.layout.output.panel_rows;
    let mut text: String = (1..=keep + 5).map(|n| format!("line {n}\n")).collect();
    text.push_str("\x1b[32mok\x1b[0m 10%\r 99%\n");
    let shell = Shell {
        live: Some(JobOutput {
            text,
            running: true,
            ..JobOutput::default()
        }),
        ..Shell::default()
    };
    let lines = texts(&crate::ui::shell_rows::rows(&entry, &shell, &ctx));
    let running = &f.config.text.shell.running;
    let at = |want: &str| lines.iter().position(|l| l.trim_end().ends_with(want));
    assert!(
        at(" 99%").is_some(),
        "洗过：颜色去掉、回车覆盖的只留后一段：{lines:?}"
    );
    assert!(lines.iter().all(|l| !l.contains('\x1b')), "{lines:?}");
    assert!(at("line 1").is_none(), "只露最后几行：{lines:?}");
    assert!(at(&format!("line {}", keep + 5)).is_some(), "{lines:?}");
    let spin = lines
        .iter()
        .position(|l| l.contains(running.as_str()))
        .expect("还在转");
    assert!(at(" 99%").unwrap() < spin, "输出在转圈上面：{lines:?}");
}

#[test]
fn a_finished_command_is_drawn_from_its_result_not_from_what_was_read() {
    let f = Fixture::new();
    let ctx = f.ctx();
    let entry = Entry::new(1, Kind::User, "echo hi".into());
    let shell = Shell {
        ran: Some(ShellRan {
            message: 1,
            exit: Some(0),
            signal: None,
            duration_ms: Some(20),
            text: "hi\n".into(),
            reason: None,
        }),
        live: Some(JobOutput {
            text: "half".into(),
            ..JobOutput::default()
        }),
        ..Shell::default()
    };
    let lines = texts(&crate::ui::shell_rows::rows(&entry, &shell, &ctx));
    assert!(
        lines.iter().any(|l| l.trim_end().ends_with("hi")),
        "{lines:?}"
    );
    assert!(lines.iter().all(|l| !l.contains("half")), "{lines:?}");
}
