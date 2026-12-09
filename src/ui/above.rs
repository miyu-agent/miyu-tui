//! 输入框上面那一块（蓝图「连核心」第 8 条）：连不上核心时整句原因红字折行写全（2026-11-03 项目主人：旧版数据根那句在
//! 左下角被截掉了后半句，选「首页中间红字折行写全」；底栏只写前面那一截）。核心是人停的（核心 CS-5）：「核心已停止」下面
//! 一行「Enter 启动」（「连核心」第 9 条）。连着的时候是空的。

use ratatui::text::{Line, Span};

use crate::app::App;
use crate::theme;
use crate::transcript::Link;

/// 这一块的几行，照 `width` 列排（首页照首页框里的字宽）。
pub(crate) fn lines(app: &App, width: u16) -> Vec<Line<'static>> {
    let link = &app.talk.transcript.link;
    let Some(reason) = link.reason() else {
        return Vec::new();
    };
    let mut out: Vec<Line<'static>> = crate::input::pieces(reason, width.max(1))
        .into_iter()
        .map(|(piece, _)| Line::styled(piece.trim_end().to_string(), theme::error()))
        .collect();
    // 人停的核心（核心 CS-5）：下面一行「Enter 启动」，键名强调色、做什么暗色，同框下的按键提示。
    if matches!(link, Link::Stopped(_)) {
        let [key, does] = &app.config.text.start_core;
        out.push(Line::from(vec![
            Span::styled(key.clone(), theme::accent()),
            Span::styled(format!(" {does}"), theme::dim()),
        ]));
    }
    out
}

/// 连不上时底栏写的那一截：原因前面「连不上核心」这样的头（到第一个冒号）；没有冒号的照全句。
pub(super) fn head(reason: &str) -> &str {
    reason
        .split_once('：')
        .or_else(|| reason.split_once(": "))
        .map_or(reason, |(head, _)| head)
}

#[cfg(test)]
mod tests {
    use super::head;

    #[test]
    fn the_status_line_keeps_only_the_head_of_a_reason() {
        assert_eq!(
            head("连不上核心：/tmp/x 是旧版 Miyu 的数据根"),
            "连不上核心"
        );
        assert_eq!(
            head("Can't connect to the core: old root"),
            "Can't connect to the core"
        );
        assert_eq!(head("没有冒号的一句"), "没有冒号的一句");
    }
}
