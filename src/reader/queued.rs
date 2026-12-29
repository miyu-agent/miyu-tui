//! 已经到了的输入里还有没有下一个事件，只问不等（`reader.rs` 的 `ready_too`）。
//!
//! crossterm 在 Windows 上一次 `poll(0)` 只读控制台的一条输入记录，这一条它不当事件（单独的 Shift、Ctrl、Alt 键）就答「没有」，
//! 后面还排着的它不看。终端粘贴时把大写字母和 `:`、`?`、`(` 这些要按 Shift 的字写成 Shift 按下、字、Shift 松开，一次粘贴就在每个
//! 这样的字前后断成好几批：下一行打头的是大写字母时，这一批正好收在回车上，前一行当场发出去（2026-12-29 用户报）。所以答
//! 「没有」时再看控制台里还排着没有，排着就接着问。只看已经到了的，没有就当场收，不等。

use std::io;
use std::time::Duration;

use ratatui::crossterm::event::poll;

/// 已经到了的里面还有没有下一个事件。
pub fn more() -> bool {
    until_empty(|| poll(Duration::ZERO), records_waiting)
}

/// `ask` 答「没有」时照 `waiting` 看是不是真没有，还排着的接着问；读不了的当没有（报错由事件流交出来）。
fn until_empty(
    mut ask: impl FnMut() -> io::Result<bool>,
    mut waiting: impl FnMut() -> bool,
) -> bool {
    loop {
        match ask() {
            Ok(true) => return true,
            Ok(false) if waiting() => {}
            Ok(false) | Err(_) => return false,
        }
    }
}

/// 控制台里还排着没读的输入记录。控制台只开一次：大段粘贴里要问很多遍。
#[cfg(windows)]
fn records_waiting() -> bool {
    use std::sync::LazyLock;

    use crossterm_winapi::{Console, Handle};

    static INPUT: LazyLock<io::Result<Console>> =
        LazyLock::new(|| Handle::current_in_handle().map(Console::from));
    INPUT.as_ref().is_ok_and(|input| {
        input
            .number_of_console_input_events()
            .is_ok_and(|count| count > 0)
    })
}

/// 别的系统上 crossterm 一次读完已经到了的，答「没有」就是没有。
#[cfg(not(windows))]
fn records_waiting() -> bool {
    false
}

#[cfg(test)]
mod tests;
