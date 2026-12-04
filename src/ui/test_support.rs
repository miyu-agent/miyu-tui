//! 正文排版测试用的夹具。

use std::cell::RefCell;

use crate::human::Human;

use crate::config::Config;
use crate::figures::Figures;
use crate::ui::rows::{Ctx, MdCache};

/// 排版要的东西：照出厂的配置，没有工具显示名（显示名就是工具名本身）。
pub struct Fixture {
    pub config: Config,
    pub human: Human,
    md: RefCell<MdCache>,
    figures: RefCell<Figures>,
    /// 链接卡片的账：测试里直接往里放卡片。
    pub cards: RefCell<crate::link_cards::LinkCards>,
    pub diagrams: RefCell<crate::diagrams::Diagrams>,
    /// 会话列表：发给别的会话的那一步点开写它的标题。
    pub sessions: Vec<crate::core::SessionInfo>,
    /// 后台任务：发给子代理的那一步点开写它的名字。
    pub board: crate::jobs::Board,
}

impl Fixture {
    pub fn new() -> Self {
        let config = Config::builtin().unwrap();
        let figures = RefCell::new(Figures::start(None, &config.figures, None, |_| true));
        let md = RefCell::new(MdCache::new(config.layout.markdown_cache));
        Self {
            config,
            human: Human::default(),
            md,
            figures,
            cards: RefCell::default(),
            diagrams: RefCell::default(),
            sessions: Vec::new(),
            board: crate::jobs::Board::default(),
        }
    }

    pub fn ctx(&self) -> Ctx<'_> {
        Ctx {
            config: &self.config,
            human: &self.human,
            indent: String::new(),
            width: 60,
            hover: None,
            frame: 0,
            md: &self.md,
            figures: &self.figures,
            cards: &self.cards,
            diagrams: &self.diagrams,
            writing: None,
            screen_rows: self.config.figures.max_rows,
            replaced: Default::default(),
            sessions: &self.sessions,
            board: Some(&self.board),
            speaker: crate::ui::voice_rows::Speaker::default(),
            shell: false,
        }
    }
}

/// 整份重排：把看得见的正文排成行，一条之间空一行。按条缓存的 `row_cache::build` 要和它排出来的一模一样。
pub fn fresh_rows(entries: &[crate::transcript::Entry], ctx: &Ctx) -> Vec<crate::ui::rows::Row> {
    use crate::ui::rows::{entry_rows, shown};
    let mut rows = Vec::new();
    for (i, entry) in entries.iter().enumerate().filter(|(_, e)| shown(e)) {
        if !rows.is_empty() {
            rows.push(ctx.row(ctx.blank_slot(), Vec::new()));
        }
        rows.extend(entry_rows(i, entry, ctx));
    }
    rows
}
