//! 伪终端里的端到端测试：`/shutdown` 停止核心并退出（蓝图「停止核心并退出」）。先问；取消的什么都不停；停止的等核心断了线才退，
//! 终端照常还原。核心那头停下来的样子由核心自己的测试守着（`crates/miyu-core/tests/serve.rs`），这里的核心由测试停。
#![cfg(unix)]

mod support;

use std::time::Duration;

use miyu_session::testkit::{Play, Script};
use support::Home;

#[test]
fn shutdown_asks_then_leaves_once_the_core_is_gone() {
    let home = Home::new(Script::new([Play::Says("一。")]));
    let mut tui = home.tui("zh_CN.UTF-8");
    tui.wait_for("开放权限");
    // 停在「取消」，再按一下回车不停：接着能用。
    tui.say("/shutdown");
    tui.wait_for_all(&["停止核心并退出？", "[ 停止并退出 ]"]);
    tui.key(b"\r");
    tui.wait_until("框关了", |l| !support::has(l, "停止核心并退出？"));
    tui.say("第一句");
    tui.wait_for("一。");
    // 停止：核心还没停好，界面等着。
    tui.say("/shutdown");
    tui.wait_for("[ 停止并退出 ]");
    tui.record();
    tui.key(b"\x1b[D");
    tui.key(b"\r");
    tui.wait_for("正在停止核心…");
    assert!(!tui.exited(), "核心还没停好");
    home.stop_core();
    let ended = tui.ended_within(support::WAIT);
    assert_eq!(ended, Some(None), "停好了自己退出，不是被信号结束的");
    tui.pump(Duration::from_millis(300));
    let out = tui.recorded();
    let left = b"\x1b[?1049l";
    assert!(
        out.windows(left.len()).any(|w| w == left),
        "离开备用屏：{:?}",
        String::from_utf8_lossy(&out)
    );
}
