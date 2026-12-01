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
