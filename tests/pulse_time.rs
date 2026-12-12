//! 伪终端里的端到端测试：运行状态行的用时紧跟在点那三格后面、隔一个空格（蓝图 `tui.md`「运行状态行和排队的消息」第 3 条；
//! 2026-12-01 主人：原来用时留着词库里最宽的词那么宽，词短时中间空出一大截）。

mod support;

use std::time::Duration;

use miyu_session::testkit::{Play, Script};
use support::Home;

#[test]
fn the_running_time_follows_the_dots() {
    let script = Script::new([Play::Holds]);
    let home = Home::with_settings(script, "");
    let mut tui = home.tui("zh_CN.UTF-8");
    tui.wait_for("开放权限");
    tui.say("topic-one");
    tui.wait_for_line("…");
    tui.pump(Duration::from_millis(1500));
    let lines = tui.lines();
    let top = lines
        .iter()
        .position(|l| l.trim_start().starts_with('╭'))
        .expect("输入框");
    let row = lines[top - 2].trim().to_string();
    // 词、三格点（没写满的留空）、一个空格、用时：`思考中.   1s`。
    let (head, time) = row.rsplit_once(' ').expect("有用时");
    assert!(
        time.ends_with('s') && time[..time.len() - 1].chars().all(|c| c.is_ascii_digit()),
        "{row:?}"
    );
    let dots = head.trim_end_matches(' ').len() - head.trim_end_matches([' ', '.']).len();
    let cells = head.len() - head.trim_end_matches([' ', '.']).len();
    assert!((1..=3).contains(&dots), "{row:?}");
    assert_eq!(cells, 3, "点那三格后面只空一格就是用时：{row:?}");
}

#[test]
fn without_words_from_the_core_the_line_starts_at_the_dots() {
    // 2026-12-12 主人：词库归核心（`status.words`），终端不留后备词库。拿不到词（这里钉的核心还不认这个方法）、核心给的是
    // 空的：不写词，那一行从点写起，前面不留空，点、用时照画。
    let home = Home::with_settings(Script::new([Play::Holds]), "");
    let mut tui = home.tui("zh_CN.UTF-8");
    tui.wait_for("开放权限");
    tui.say("topic-two");
    tui.wait_for_line("…");
    tui.pump(Duration::from_millis(1500));
    let lines = tui.lines();
    let top = lines
        .iter()
        .position(|l| l.trim_start().starts_with('╭'))
        .expect("输入框");
    let row = &lines[top - 2];
    let text = row.trim();
    assert!(text.starts_with('.'), "从点写起：{row:?}");
    assert!(text.ends_with('s'), "用时照写：{row:?}");
    // 运行状态行从正文的字那一列起（2026-11-03 项目主人：和正文输出内容对齐）：点就在她那句「…」那一列，前面不留出词的空位。
    let indent = |l: &str| l.chars().take_while(|c| c.is_whitespace()).count();
    let reply = lines.iter().rfind(|l| l.trim() == "…").expect("她那一句");
    assert_eq!(
        indent(row),
        indent(reply),
        "点前面不留出词的空位：{row:?}\n{}",
        lines.join("\n")
    );
}
