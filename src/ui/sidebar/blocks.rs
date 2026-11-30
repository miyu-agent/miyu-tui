//! 包放在侧边栏的块（蓝图「挂载位」第 6 条，SL-4；2026-11-30 主人定「终端也跟」：和自带的平起平坐）：一块是 `side` 上的一件
//! 部件，名字 `pkg:<包>/<块>`，照配置排先后、藏、限行数，没写进配置的接在自带的后面、块之间照核心推来的先后。画法、点击区、
//! 展开收起照「界面块」第 5～7 条（`ui/widget/`）；排先后、件间空行、滚由挂载位管。

use ratatui::Frame;
use ratatui::layout::Rect;

use super::super::layout::slot::{Laid, Part};
use super::super::widget::{Drawn, mark, sidebar_block};
use super::parts::Side;
use crate::app::Seen;
use crate::config::slots::package_part;
use crate::widgets::{Block, Place};

/// 一块。
pub struct Package<'b> {
    block: &'b Block,
    name: String,
    drawn: Drawn,
    /// 点块里没带动作的地方展开收起（「界面块」第 5 条）。
    toggle: bool,
}

/// 这一刻推来、有内容的侧边栏块，照核心给的先后。
pub fn all<'b>(seen: &'b Seen) -> Vec<Package<'b>> {
    seen.link
        .widgets
        .shown(Place::Sidebar)
        .map(|block| Package {
            block,
            name: package_part(&block.package, &block.id),
            drawn: Drawn::default(),
            toggle: false,
        })
        .collect()
}

impl Part<Side<'_, '_>> for Package<'_> {
    fn name(&self) -> &str {
        &self.name
    }

    /// 一块最多 `sidebar_rows` 行（「界面块」第 4 条，连标题），点开了的不限；配置里限了行数的再照它收（照「界面块」第 5 条
    /// 自己收，挂载位不用再截，只有一行省略）。配置限的是上限，点开也不越过它：展开收起只在点开以后露得更多时有。
    fn lay(&mut self, side: &Side, width: u16, rows: usize) -> Laid {
        let seen = side.seen;
        let own = seen.config.layout.widgets.sidebar_rows;
        let limit = (rows > 0).then_some(rows);
        let expanded = seen.link.widgets.is_expanded(self.block);
        let cap = if expanded {
            limit
        } else {
            Some(limit.map_or(own, |limit| limit.min(own)))
        };
        self.drawn = sidebar_block(seen, self.block, width, cap);
        self.toggle = expanded || (self.drawn.cut && limit.is_none_or(|limit| limit > own));
        Laid::Lines(self.drawn.lines.clone())
    }

    fn placed(&mut self, frame: &mut Frame, area: Rect, shown: (usize, usize), side: &mut Side) {
        let screen = &mut *side.screen;
        mark(
            frame,
            area,
            shown,
            (self.block, &self.drawn, self.toggle),
            (screen.pointer, &mut screen.widget_spots),
        );
    }
}
