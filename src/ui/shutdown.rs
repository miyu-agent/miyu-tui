//! 停止核心并退出时问人的框（蓝图「停止核心并退出」第 2 条）：盖在输入框上面，标题「停止核心并退出？」，下面写会一起停下的，
//! 空一行，一排两个按钮，停着的铺选中色（同 `prefix_ask.rs`）。

use ratatui::style::Style;
use ratatui::text::{Line, Span};

use super::panel::{self, Chrome};
use crate::config::ShutdownTexts;

/// 框的标题和一行行（交给 `panels.rs`）；按钮那一行在映射里是 `Some(0)`，点击照横坐标认哪个（`app/shutdown.rs`）。
pub fn lines(
    button: usize,
    words: &ShutdownTexts,
    width: u16,
    max: usize,
) -> (Chrome, Vec<Line<'static>>, Vec<Option<usize>>) {
    let plain = |text: &str| {
        let spans = vec![Span::styled(text.to_string(), Style::new())];
        (None, panel::item(false, spans, None, width))
    };
    let mut rows: Vec<panel::Row> = words.notes.iter().map(|n| plain(n)).collect();
    rows.push(plain(""));
    rows.push(super::prefix_ask::buttons(&words.buttons, button, width));
    // 窗口矮得放不下的，留最下面的（按钮那一行）。
    let rows = rows.split_off(rows.len().saturating_sub(max));
    let (map, lines) = rows.into_iter().unzip();
    (Chrome::new(&words.title, Vec::new()), lines, map)
}

#[cfg(test)]
mod tests {
    use crate::config::Config;

    fn drawn(max: usize) -> (String, Vec<String>, Vec<Option<usize>>) {
        let config = Config::builtin().unwrap();
        let (chrome, lines, map) = super::lines(0, &config.text.shutdown, 60, max);
        let title = chrome.title.iter().map(|s| s.content.to_string()).collect();
        let lines = (lines.iter())
            .map(|l| l.to_string().trim_end().to_string())
            .collect();
        (title, lines, map)
    }

    #[test]
    fn the_box_says_what_else_stops_then_two_buttons() {
        let (title, lines, map) = drawn(20);
        assert_eq!(title, "停止核心并退出？");
        assert_eq!(
            lines,
            [
                "  将断开其他终端界面和网页界面",
                "  将停止通讯平台的机器人",
                "  将中断正在进行的回答和后台命令",
                "",
                "  [ 停止并退出 ]  [ 取消 ]"
            ]
        );
        assert_eq!(map, [None, None, None, None, Some(0)], "按钮那一行点得到");
    }

    #[test]
    fn a_short_box_keeps_the_buttons() {
        let (_, lines, _) = drawn(1);
        assert_eq!(lines, ["  [ 停止并退出 ]  [ 取消 ]"]);
    }
}
