//! 思考那一行（蓝图 `tui.md`「时间线」第 5 条）：`图标 名字 · 用时 · 估的 token 数`，收着、下面没有滚着的预览时再接
//! ` · 那一小段`。名字是思考摘要的标题（2026-12-15 照网页 77ce3b7b），没有标题的写「思考中」「已思考」。认标题、那一小段的
//! 原文在 `transcript/thought.rs`。

use ratatui::style::Style;
use ratatui::text::Span;
use unicode_width::UnicodeWidthStr;

use super::super::rows::Ctx;
use crate::meter;
use crate::theme;
use crate::transcript::{Step, StepKind};

/// 那一小段至少要露几列才接：再窄只剩个 `…`，不如不接。
const PEEK_MIN: usize = 4;

/// 先截标题时它至少留几列：再窄的整行照常从后面截。
const NAME_MIN: usize = 8;

/// 思考那一行的字（图标在内）。`width` 是能写几列：太长的先截标题，用时、token 数留着；那一小段接在最后，一行放得下
/// 多少放多少，放不下的从前面截掉、打头写 `…`。
pub(super) fn title(step: &Step, style: Style, width: u16, ctx: &Ctx) -> Vec<Span<'static>> {
    let StepKind::Thought { text } = &step.kind else {
        return Vec::new();
    };
    let sep = crate::sheet::sep();
    let icon = format!("{} ", ctx.config.icons.think);
    let room = usize::from(width).saturating_sub(icon.width());
    // 用时、估的 token 数（2026-10-24 项目主人：只写数字；只给加密思考、没有原文的不写）。
    let mut tail = format!("{sep}{}", meter::seconds(step.elapsed()));
    let tokens = meter::estimate_tokens(text.trim());
    if tokens > 0 {
        tail.push_str(&sep);
        tail.push_str(&meter::short(tokens));
    }
    let name = match step.thought_title() {
        // 标题是模型写的：看不见的字换成记号；放不下先截它（同网页：标题照对象截）。
        Some(title) => {
            let title = crate::tabs::printable(title);
            let left = room.saturating_sub(tail.width());
            if left >= NAME_MIN {
                crate::cells::clip(&title, left)
            } else {
                title.into_owned()
            }
        }
        None if step.busy() => ctx.config.text.thinking.clone(),
        None => ctx.config.text.thought.clone(),
    };
    let label = crate::cells::clip(&format!("{name}{tail}"), room);
    let left = room.saturating_sub(label.width() + sep.width());
    let mut spans = vec![Span::styled(icon, style), Span::styled(label, style)];
    if peeks(step, ctx) && left >= PEEK_MIN {
        let chars = ctx.config.timeline.peek_chars;
        let peek = step.thought_peek(chars);
        let peek = crate::cells::tail_words(&crate::tabs::printable(&peek), chars, left);
        if !peek.is_empty() {
            spans.push(Span::styled(sep, style));
            spans.push(Span::styled(peek, text_style(style)));
        }
    }
    spans
}

/// 下面滚着显示最后几行（`step.rs` 的 `preview`）：有字、思考预览不是 0 行。
pub(super) fn rolls(step: &Step, ctx: &Ctx) -> bool {
    matches!(&step.kind, StepKind::Thought { text } if !text.trim().is_empty())
        && ctx.config.timeline.thought_rows > 0
}

/// 那一行后面接那一小段：收着（没铺开全文）、下面又没有滚着的预览时（同网页：滚着的窗口露着时不接，免得同一截字写两遍）。
fn peeks(step: &Step, ctx: &Ctx) -> bool {
    !step.opened(&ctx.config.timeline) && !rolls(step, ctx)
}

/// 思考的字：平时用主题的 `thought`；悬停（`style` 亮了一档）时用同色系亮一档的 `thought_hover`。
pub(super) fn text_style(style: Style) -> Style {
    if style == theme::dim() {
        theme::thought()
    } else {
        theme::thought_hover()
    }
}
