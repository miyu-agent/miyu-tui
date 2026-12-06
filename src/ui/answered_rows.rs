//! 回答了提问（蓝图 `tui.md`「确认和提问的抽屉」第 6 条，2026-10-26 项目主人定）：不进时间线，照你说的话的样子画——左边
//! 一根暗色竖线、上下各一行空竖线（同别处来的话）；第一行暗色「你回答了 N 个问题」，下面一问一答（几问之间空一行）：问题
//! 原文暗色，照宽度折行；下一行「→ 回答」照常的颜色，自己写的几行照原样分行，后面几行和「→」后面的字对齐（2026-12-07 主人经 LiteMiyu
//! 转来：「提问，选择了回答之后显示的不是问题和回答」，原来一道一行「短名 → 答案」，问的那一整句没了）。

use ratatui::style::Style;
use ratatui::text::Span;
use unicode_width::UnicodeWidthStr;

use super::rows::{Ctx, Row};
use crate::input::wrap_words;
use crate::theme;
use crate::transcript::Entry;

/// 排成的行：头一行、一问一答（`app/drawer.rs` 的 `report_into` 写好的），上下各一行空竖线。
pub fn rows(entry: &Entry, ctx: &Ctx) -> Vec<Row> {
    let bar = Span::styled(ctx.config.layout.user_bar.clone(), theme::dim());
    let mut out = vec![ctx.row(bar.clone(), Vec::new())];
    plain(
        &mut out,
        entry.text.trim_matches('\n'),
        theme::dim(),
        &bar,
        ctx,
    );
    let mark = ctx.config.text.drawer.answer_mark.as_str();
    for (i, pair) in entry.answers.iter().enumerate() {
        // 几问之间空一行（一根空竖线），同 LiteMiyu 同一天的样子。
        if i > 0 {
            out.push(ctx.row(bar.clone(), Vec::new()));
        }
        plain(&mut out, &pair.question, theme::dim(), &bar, ctx);
        answer(&mut out, &pair.answer, mark, &bar, ctx);
    }
    out.push(ctx.row(bar, Vec::new()));
    out
}

/// 一段字照宽度折行，一种颜色；原文里的换行照原样分行。
fn plain(out: &mut Vec<Row>, text: &str, style: Style, bar: &Span<'static>, ctx: &Ctx) {
    for line in text.split('\n') {
        let mut first = true;
        for piece in wrap_words(line, ctx.width.max(1)) {
            let text = line[piece.start..piece.end].trim_end_matches('\n');
            let mut row = ctx.row(bar.clone(), vec![Span::styled(text.to_string(), style)]);
            row.joined = !std::mem::take(&mut first);
            out.push(row);
        }
    }
}

/// 「→ 回答」：头一行带记号（复制时带上），折下来的、自己写的后面几行空出记号那么宽，和记号后面的字对齐（空的那一截是
/// 引子，复制时不带）。
fn answer(out: &mut Vec<Row>, text: &str, mark: &str, bar: &Span<'static>, ctx: &Ctx) {
    let indent = mark.width();
    let width = ctx.width.saturating_sub(u16::try_from(indent).unwrap_or(0));
    let pad = " ".repeat(indent);
    for (n, line) in text.split('\n').enumerate() {
        for (i, piece) in wrap_words(line, width.max(1)).into_iter().enumerate() {
            let text = line[piece.start..piece.end]
                .trim_end_matches('\n')
                .to_string();
            let mut row = if n == 0 && i == 0 {
                let spans = vec![Span::raw(mark.to_string()), Span::raw(text)];
                ctx.row(bar.clone(), spans)
            } else {
                ctx.led_row(
                    bar.clone(),
                    vec![Span::raw(pad.clone())],
                    vec![Span::raw(text)],
                )
            };
            row.joined = i > 0;
            out.push(row);
        }
    }
}

#[cfg(test)]
mod tests;
