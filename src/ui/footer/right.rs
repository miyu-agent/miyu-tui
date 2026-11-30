//! 底栏右段（蓝图「挂载位」第 4、6 条，SL-2、SL-4）：用量那一格是出厂的部件 `usage`，包放在底栏的块一块一件、部件名
//! `pkg:<包>/<块>`，照 `[[tui.footer]]` 排先后、藏；没写进配置的块照「界面块」第 2 条在用量前面、块之间照核心推来的先后，
//! 挤的时候最先丢（`keep` 是 0，第 1 条）。最多几格照 `status_cells`，藏起来的不占。

use ratatui::layout::Rect;
use ratatui::text::Span;
use unicode_width::UnicodeWidthStr;

use super::{Hits, Meta, Part, hovered};
use crate::app::{Screen, Seen};
use crate::config::slots::{FOOTER_RIGHT, arrange, package_part};
use crate::theme;
use crate::ui::usage_cell::{self, Hit};
use crate::ui::widget::{Kind, Spot};
use crate::widgets::Block;

/// 右段的几格，照配置排好；连同每一格是哪一块放的（不是块的是 `None`）。
pub(super) fn cells<'a>(
    seen: &Seen<'a>,
    screen: &Screen,
    spin: usize,
) -> (Vec<Part>, Vec<Option<&'a Block>>) {
    let status = crate::ui::widget::status(seen);
    let names: Vec<String> = status
        .iter()
        .map(|(_, _, b)| package_part(&b.package, &b.id))
        .collect();
    let mut known: Vec<&str> = names.iter().map(String::as_str).collect();
    known.extend(FOOTER_RIGHT);
    let (order, _) = arrange(&known, &seen.config.layout.footer);
    // 自动朗读开着：用量前面暗色写一格「自动朗读」（设计 20 第七节；`/auto-read` 开关，只在这个终端里）；用量藏起来的写在最后。
    let mut read_tag = (seen.link.voice.auto_read && seen.link.voice.tts()).then(|| {
        let tag = seen.config.text.voice.auto_tag.clone();
        Part::new(0, vec![Span::styled(tag, theme::dim())])
    });
    let mut blocks_left = seen.config.layout.widgets.status_cells;
    let mut cells = Vec::new();
    let mut owners = Vec::new();
    for (name, _) in order {
        if let Some(at) = names.iter().position(|n| n == name) {
            if blocks_left == 0 {
                continue;
            }
            blocks_left -= 1;
            let (text, style, block) = &status[at];
            cells.push(Part::new(0, vec![Span::styled(text.clone(), *style)]));
            owners.push(Some(*block));
        } else if name == FOOTER_RIGHT[0] {
            cells.extend(read_tag.take());
            cells.extend(usage(seen, screen, spin));
        }
        owners.resize(cells.len(), None);
    }
    cells.extend(read_tag.take());
    owners.resize(cells.len(), None);
    (cells, owners)
}

/// 用量那一格（`usage_cell.rs`）：环、累计、花费；卡住的红字加「压缩」，正在压的转圈。一件几格的照原来的先后挨着。
fn usage(seen: &Seen, screen: &Screen, spin: usize) -> Vec<Part> {
    let facts = usage_cell::Facts {
        t: &seen.talk.transcript,
        preview: seen.talk.preview,
        total: seen.talk.usage_total(),
        spent: seen.spent(),
        texts: &seen.config.text.usage_cell,
        spinner: &seen.config.timeline.spinner,
    };
    usage_cell::pieces(&facts, spin, hovered(screen))
        .into_iter()
        .map(Part::from)
        .collect()
}

/// 底栏上界面块那几格、用量那一格在哪：右边那一段右对齐，留下的格子照先后排、之间 ` · `（`tight` 的一个空格）；块那几格
/// 照 `owners` 认是哪一块放的（悬停时说是哪个软件放的）。
pub(super) fn spots(
    area: Rect,
    right_w: usize,
    (meta, widths, kept): (&[Meta], &[usize], &[bool]),
    owners: &[Option<&Block>],
) -> (Vec<Spot>, Hits) {
    let mut x = usize::from(area.right()).saturating_sub(right_w);
    let mut spots = Vec::new();
    let mut hits = Hits::default();
    let mut first = true;
    let sep = crate::sheet::sep().width();
    for (i, (&w, _)) in widths
        .iter()
        .zip(kept)
        .enumerate()
        .filter(|(_, (_, k))| **k)
    {
        let (tight, hit) = meta.get(i).copied().unwrap_or_default();
        if !first {
            x += if tight { 1 } else { sep };
        }
        first = false;
        let rect = Rect::new(
            u16::try_from(x).unwrap_or(0),
            area.y,
            u16::try_from(w).unwrap_or(0),
            1,
        );
        if let Some(Some(block)) = owners.get(i) {
            spots.push(Spot {
                rect,
                package: block.package.clone(),
                id: block.id.clone(),
                what: Kind::Status,
            });
        }
        match hit {
            Some(Hit::Compact) => hits.compact = rect,
            Some(Hit::Usage) if hits.usage.width == 0 => hits.usage = rect,
            Some(Hit::Usage) => hits.usage = hits.usage.union(rect),
            None => {}
        }
        x += w;
    }
    (spots, hits)
}
