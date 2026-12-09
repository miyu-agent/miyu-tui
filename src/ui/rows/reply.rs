//! 她的回答排成行（蓝图 `tui.md`「她的回答：Markdown」、「正文」第 8 条）：按 Markdown 排，查 Markdown 缓存；长回答一截一截排
//! （[`parts`]），按条记着的行一截一截记、一截一截放（`row_cache`），离视口远的那几截只留行数。
//!
//! 一截一截排是 2026-12-09 搬 LiteMiyu 2 清单第 6 项（蓝图「量尺」长回答）：原来一篇 1 MiB 的回答排好的行整篇留着、Markdown
//! 缓存里再留一份，收完常驻多 28 倍；流式时每帧整篇的行重新拼一遍。切在 `markdown::stream::cuts` 的切口上：在那里切开、
//! 分开排、中间空一行接上，和整篇一起排一模一样（流式时只排最后一块用的就是它）。

use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;

use super::{Ctx, Row, Target, md_row};
use crate::markdown::{self, MdLine};
use crate::theme;
use crate::transcript::{Entry, Kind};
use crate::ui::{figure_rows, link_card, md_cache};

/// 回答长过这么多字节的一截一截排，一截至少这么长（照 LiteMiyu 2 的 64 kB）：一截约四五百行、十来屏，视口附近留两三截。
pub const PART: usize = 64 * 1024;

/// 缓存认的键：字、点过的 `<details>`、换过几次主题的哈希（颜色烤在排好的行里，换了主题要重排）。
pub(super) fn cache_key(text: &str, details: &[usize], language: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    (text, details, language).hash(&mut hasher);
    theme::generation().hash(&mut hasher);
    hasher.finish()
}

/// 排 Markdown 用的几样：语言、公式、界面的字、制表符多宽。
fn kit<'a>(ctx: &'a Ctx) -> markdown::Kit<'a> {
    markdown::Kit {
        languages: &ctx.config.languages,
        math: &ctx.config.math,
        labels: &ctx.config.text.markdown,
        tab: ctx.config.layout.output.tab,
        addresses: ctx.shell,
    }
}

/// 画出来的那一段字：模型的回答常以换行开头、结尾，前后的空行不画。
pub fn body(entry: &Entry) -> &str {
    entry.text.trim_matches('\n')
}

/// 这一条要不要一截一截排：长过 [`PART`]、找得到切口的回答，交回每一截在 [`body`] 里的字节范围，从前往后、首尾相接，
/// 除了最后一截都至少 [`PART`] 长；别的是 `None`，整条一起排。流式时也切：切口前面的字不会再变，前面那几截排一次就
/// 一直用，每帧只排最后一截。
pub fn parts(entry: &Entry) -> Option<Vec<Range<usize>>> {
    if entry.kind != Kind::Reply || entry.segment.is_some() {
        return None;
    }
    let text = body(entry);
    if text.len() <= PART {
        return None;
    }
    let mut out = Vec::new();
    let mut start = 0;
    for cut in markdown::stream::cuts(text) {
        if cut - start >= PART {
            out.push(start..cut);
            start = cut;
        }
    }
    if out.is_empty() {
        return None;
    }
    out.push(start..text.len());
    Some(out)
}

/// 第 `index` 条回答（一截一截排的）在 `range` 那一截排成的行：不是最后一截的末尾空一行，接上下一截和整篇一起排的一样。
/// 正在收的最后一截照整篇那样排（切口前那一截记着，每帧只排后面的）；别的不进 Markdown 缓存：一截不长，现排就快，记着的
/// 行放掉了再排也只是这一截。
pub fn part_rows(index: usize, entry: &Entry, ctx: &Ctx, range: Range<usize>) -> Vec<Row> {
    let text = body(entry);
    let last = range.end == text.len();
    let streaming = ctx.writing == Some(entry.id);
    let part = &text[range];
    let lines = if streaming && last {
        md_lines(index, entry, ctx, part)
    } else {
        // 写完了：Markdown 缓存里记着的这一条（流式时最后一截的）用不上了，放掉，别留一份。
        if !streaming {
            ctx.md.borrow_mut().forget(index);
        }
        let mut lines = markdown::render(part, ctx.width, &kit(ctx), &entry.details);
        // 同 `markdown::stream::join`：两截中间空一行。
        if !last && !lines.is_empty() {
            lines.push(markdown::stream::gap());
        }
        lines
    };
    rows_of(index, entry, lines, ctx)
}

/// 她的回答：按 Markdown 排（蓝图 `tui.md`「她的回答：Markdown」），查缓存。
pub(super) fn reply_rows(index: usize, entry: &Entry, ctx: &Ctx) -> Vec<Row> {
    let lines = md_lines(index, entry, ctx, body(entry));
    rows_of(index, entry, lines, ctx)
}

/// 第 `index` 条回答的 `text`（整篇，或者正在收的最后一截）排成 Markdown 行，查缓存。
fn md_lines(index: usize, entry: &Entry, ctx: &Ctx, text: &str) -> Vec<MdLine> {
    let language = ctx.config.language.code();
    let render = |part: &str| markdown::render(part, ctx.width, &kit(ctx), &entry.details);
    // 正在收的：切口前面那一截排好记着，每帧只排后面那一截（W-1317，`markdown/stream.rs`）；整篇的缓存每帧都对不上，
    // 不查它。写完了照整篇排、记进整篇的缓存，和两截接起来的一模一样（`stream_tests.rs` 守着）。
    let streaming = ctx.writing == Some(entry.id);
    // 前半截超过整篇缓存的上限（`md_cache::KEEP_UP_TO`）的照整篇现排，不多记一份。
    let cuts = if streaming {
        markdown::stream::cuts(text)
    } else {
        Vec::new()
    };
    match cuts.last().filter(|at| **at <= md_cache::KEEP_UP_TO) {
        Some(&at) => {
            let head = ctx.md.borrow_mut().head(
                index,
                (text, &cuts),
                ctx.width,
                |part| cache_key(part, &entry.details, language),
                render,
            );
            markdown::stream::join(head, render(&text[at..]))
        }
        None => {
            let hash = cache_key(text, &entry.details, language);
            ctx.md
                .borrow_mut()
                .lines(index, (hash, text.len()), ctx.width, || render(text))
        }
    }
}

/// 排好的 Markdown 行放进正文：写完了的回答里独占一行的链接，核心交回了卡片的换成卡片（蓝图「链接卡片」第 1 条）。
fn rows_of(index: usize, entry: &Entry, lines: Vec<MdLine>, ctx: &Ctx) -> Vec<Row> {
    let cards = ctx.writing != Some(entry.id);
    let mut out: Vec<Row> = Vec::new();
    let mut last_card: Option<String> = None;
    // 卡片前后各空一行，已经有空行的不再补（同一天项目主人报：上下没有空行）。
    let mut gap_after = false;
    for line in lines {
        let card = line
            .card
            .clone()
            .filter(|_| cards)
            .and_then(|url| ctx.cards.borrow_mut().card(&url).cloned().map(|c| (url, c)));
        match card {
            // 一个链接折成好几行的：卡片只画一次，别的行不要。
            Some((url, _)) if last_card.as_deref() == Some(url.as_str()) => {}
            Some((url, card)) => {
                if out.last().is_some_and(|r| !link_card::blank(r)) {
                    out.push(ctx.row(ctx.blank_slot(), Vec::new()));
                }
                gap_after = true;
                out.extend(link_card::rows(
                    &ctx.blank_slot(),
                    &line.lead,
                    &url,
                    &card,
                    ctx,
                ));
                last_card = Some(url);
            }
            None => {
                last_card = None;
                let rows = match &line.figure {
                    Some(figure) => figure_rows::rows(line.lead.clone(), figure, ctx),
                    None => vec![details_row(index, line, ctx)],
                };
                if std::mem::take(&mut gap_after)
                    && rows.first().is_some_and(|r| !link_card::blank(r))
                {
                    out.push(ctx.row(ctx.blank_slot(), Vec::new()));
                }
                out.extend(rows);
            }
        }
    }
    out
}

/// 一行 Markdown；是 `<details>` 标题的，整行能点，悬停变亮（蓝图「她的回答：Markdown」第 15 条）。
fn details_row(index: usize, line: MdLine, ctx: &Ctx) -> Row {
    let Some(k) = line.details else {
        return md_row(line, ctx);
    };
    let target = Target::Details(index, k);
    let mut row = md_row(line, ctx);
    row.target = Some(target);
    if ctx.hover == Some(target) {
        for span in &mut row.line.spans {
            span.style = span.style.patch(theme::hover());
        }
    }
    row
}

#[cfg(test)]
mod test_support;
#[cfg(test)]
pub use test_support::*;
#[cfg(test)]
mod tests;
