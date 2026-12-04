//! 这一轮排成哪几行（图纸 `shellhook.md`「印什么」）：只排你这一句后面的，照终端界面的排法（`ui/rows.rs` 的
//! `entry_rows`），你说的那句 fish 已经重放过了，不再排。

use std::cell::RefCell;

use ratatui::text::Line;

use super::printed::Printed;
use crate::config::Config;
use crate::diagrams::Diagrams;
use crate::figures::Figures;
use crate::human::Human;
use crate::link_cards::LinkCards;
use crate::transcript::Transcript;
use crate::ui::rows::{Ctx, MdCache, Row, Target, entry_rows, shown};

/// 排哪几条。
#[derive(Debug, Clone)]
pub enum Scope {
    /// 这几轮（说话开的那一轮、接着叫醒她的那几轮；还没开轮的是空的，什么都不排）：从第一轮的第一条起，到排进来一轮
    /// 不在里面的为止（后台回报接上叫醒的那一轮时，后面你说话开的那一轮不印：2026-10-20 验收 bash 印了两遍）。
    Turns(Vec<u64>),
    /// 全部（后台回报印任务结束的那几行，正文里只有它们）。
    All,
}

/// 排版要的几样：Markdown 的缓存、图、链接卡片、mermaid 图。回答里的图、公式不画（还没做），那几样照空的；她展示的图在
/// kitty 里画（`picture.rs`，排期第 33 条）。
pub struct Media {
    md: RefCell<MdCache>,
    figures: RefCell<Figures>,
    pub(super) cards: RefCell<LinkCards>,
    diagrams: RefCell<Diagrams>,
    /// 她展示的图（`picture.rs`）。
    pub(super) pictures: RefCell<super::picture::Pictures>,
}

impl Media {
    /// 照配置备好。
    pub fn new(config: &Config) -> Self {
        Self {
            md: RefCell::new(MdCache::new(config.layout.markdown_cache)),
            figures: RefCell::new(Figures::start(None, &config.figures, None, |_| true)),
            cards: RefCell::default(),
            diagrams: RefCell::default(),
            // 测试里不画（照跑测试那台机器的终端认会变）。
            pictures: RefCell::new(if cfg!(test) {
                super::picture::Pictures::none()
            } else {
                super::picture::Pictures::detect(
                    |name| std::env::var(name).ok(),
                    super::picture::Pictures::cell(),
                )
            }),
        }
    }
}

/// 照这几样排。
pub struct View<'a> {
    pub config: &'a Config,
    pub human: &'a Human,
    pub media: &'a Media,
    /// 后台任务、待办。
    pub board: &'a crate::jobs::Board,
    /// 终端多宽。
    pub width: u16,
    /// 终端多高：图最多占几行照它。
    pub height: u16,
    /// 转圈转到第几帧。
    pub frame: usize,
    /// 放声音的情况：语音条照它画 `►`、`■`、「无法播放」（`turn/clips.rs`）。
    pub speaker: crate::ui::voice_rows::Speaker<'a>,
}

impl View<'_> {
    /// 照 `scope` 排的几条排成行，一条之间空一行，和全屏一样；你说的话 fish 已经重放过了，不排。`spinning` 的（活动区），
    /// 还在等第一个字的末尾转着。
    ///
    /// 另交回前几行定下来了：从第一段还没收好的时间线（进行中只露最新几步，收好了收成一行）、末尾转着的
    /// 起，往下的还会变，不能先印进终端的滚动历史（图纸「怎么印」第 2 条）。
    pub fn rows_held(
        &self,
        transcript: &Transcript,
        scope: Scope,
        spinning: bool,
    ) -> (Vec<Row>, usize) {
        let ctx = self.ctx(transcript);
        let first = match &scope {
            Scope::Turns(turns) => turns.iter().min().copied(),
            Scope::All => None,
        };
        let from = match &scope {
            Scope::All => 0,
            // 这一轮的第一条起：任务结束的那几行这类不带回合号的，接在这一轮里的照样排。
            Scope::Turns(_) => transcript
                .entries
                .iter()
                // 你说的那句在正文最前面（发之前先画上的、藏着，`turn.rs`），不算：从这一轮第一条画得出来的起（实测：接上的会话
                // 补发的那一页排在它后面）。答话时插的话被听到时挪到这一轮开头，算（2026-10-23 实测：原来跳过了）。
                .position(|e| !e.hidden && e.turn.zip(first).is_some_and(|(t, o)| t >= o))
                .unwrap_or(transcript.entries.len()),
        };
        let mut rows = Vec::new();
        let mut held = None;
        // 排进来一轮不在里面的（她说的、收尾行带着回合号）就停：不带回合号的（任务结束的那几行）照样排。
        let outside = |e: &crate::transcript::Entry| match (&scope, e.turn) {
            (Scope::Turns(turns), Some(t)) => {
                e.kind != crate::transcript::Kind::User && !turns.contains(&t)
            }
            _ => false,
        };
        let picked = transcript
            .entries
            .iter()
            .enumerate()
            .skip(from)
            .take_while(|(_, e)| !outside(e));
        // 你说的话：开这一轮的那句 fish 已经重放过了（在 `from` 前面），这一轮里的是答话时插的（`turn/interject.rs`），照画。
        let talks = matches!(scope, Scope::Turns(_));
        for (i, entry) in
            picked.filter(|(_, e)| (talks || e.kind != crate::transcript::Kind::User) && shown(e))
        {
            if !rows.is_empty() {
                rows.push(ctx.row(ctx.blank_slot(), Vec::new()));
            }
            if held.is_none() && entry.segment.as_ref().is_some_and(|s| !s.settled()) {
                held = Some(rows.len());
            }
            // 展示的那几行记上是哪一条（排的时候不一定带）：图、路径照它找（`lines_held`）。
            let shown = entry.shown.is_some();
            let timeline = entry.segment.is_some();
            rows.extend(
                {
                    let rows = entry_rows(i, entry, &ctx);
                    if timeline { railed(rows, &ctx) } else { rows }
                }
                .into_iter()
                .map(|mut row| {
                    if shown && row.target.is_none() {
                        row.target = Some(Target::Entry(i));
                    }
                    row
                }),
            );
        }
        let held = held.unwrap_or(rows.len());
        if spinning && transcript.waiting() {
            rows.extend(crate::ui::tail_rows(&ctx));
        }
        (rows, held)
    }

    /// 定下来要印进滚动历史的行：只要画出来的样子，前面空一行和提示符那一行隔开（2026-10-20 项目主人验收）。展示的卡片在
    /// shell 里点不开：「点击打开」那一行换成文件的路径（同一天项目主人：点不开的不必印）。`todos` 时末尾接待办。末尾不转：
    /// 收工时还有一轮在等第一个字（`/loop` 回执的同一刻开了第一次那一轮，不是这句话开的、不跟），转圈留在提示符上面擦不掉
    /// （2026-11-18 截图）。
    pub fn lines(&self, transcript: &Transcript, scope: Scope, todos: bool) -> Vec<Printed> {
        self.laid(transcript, scope, todos, false).0
    }

    /// 活动区里画的行：同 [`View::lines`]，还在等第一个字的末尾转着；另交回前几行定下来了（[`View::rows_held`]；末尾接的
    /// 待办不算）。
    pub fn lines_held(
        &self,
        transcript: &Transcript,
        scope: Scope,
        todos: bool,
    ) -> (Vec<Printed>, usize) {
        self.laid(transcript, scope, todos, true)
    }

    fn laid(
        &self,
        transcript: &Transcript,
        scope: Scope,
        todos: bool,
        spinning: bool,
    ) -> (Vec<Printed>, usize) {
        let open = &self.config.text.shown.open;
        let mut lines: Vec<Printed> = Vec::new();
        let (rows, held_rows) = self.rows_held(transcript, scope, spinning);
        let mut held = None;
        let mut pictured = None;
        for (i, row) in rows.into_iter().enumerate() {
            if i == held_rows {
                held = Some(lines.len());
            }
            // 她展示的图那一条的头一行（排期第 33 条）：画得了的换成图，画不了、读到了本地的下面接一行路径。
            if let Some(Target::Entry(at)) = row.target
                && pictured != Some(at)
                && let Some(shown) = transcript.entries.get(at).and_then(|e| e.shown.as_ref())
                && shown.image()
            {
                pictured = Some(at);
                if let Some(picture) = self.picture(shown, &row) {
                    lines.extend(picture.into_iter().map(Printed::from));
                    continue;
                }
                if let crate::shown_files::Found::Here(path) = crate::shown_files::find(shown) {
                    let indent = " ".repeat(usize::from(row.content_x));
                    let path = format!("{indent}{}", path.display());
                    lines.push(Printed::of(row));
                    lines.push(Line::styled(path, crate::theme::dim()).into());
                    continue;
                }
            }
            if row.plain().trim() == open.trim() {
                if let Some(path) = shown_path(transcript, row.target) {
                    let indent = " ".repeat(usize::from(row.content_x));
                    lines.push(Line::styled(format!("{indent}{path}"), crate::theme::dim()).into());
                }
                continue;
            }
            lines.push(Printed::of(row));
        }
        // 开头的空行（只有缩进、两格槽的也算）去掉，再空一行：不然等第一个字时空两行（2026-10-20 项目主人验收）。
        let mut held = held.unwrap_or(lines.len());
        while lines
            .first()
            .is_some_and(|l| l.line.spans.iter().all(|s| s.content.trim().is_empty()))
        {
            lines.remove(0);
            held = held.saturating_sub(1);
        }
        if todos {
            let list =
                crate::ui::todo_lines(self.board, self.config, self.width.saturating_sub(2), false);
            if !list.is_empty() {
                lines.push(Printed::default());
                lines.extend(list.into_iter().map(|l| {
                    let mut spans = vec![ratatui::text::Span::raw("  ")];
                    spans.extend(l.spans);
                    Line::from(spans).into()
                }));
            }
        }
        if !lines.is_empty() {
            lines.insert(0, Printed::default());
            held += 1;
        }
        (lines, held)
    }

    /// 打的 `/dream` 整理时的那一块（同终端界面接在正文末尾的，`ui::dream_rows`），前面空一行和提示符那一行隔开。
    pub fn dream_lines(
        &self,
        transcript: &Transcript,
        dream: &crate::dream::Dream,
    ) -> Vec<Line<'static>> {
        let ctx = self.ctx(transcript);
        let mut lines: Vec<Line<'static>> =
            crate::ui::dream_rows(dream, &ctx, std::time::Instant::now())
                .into_iter()
                .map(|row| row.line)
                .skip_while(|l| l.spans.iter().all(|s| s.content.trim().is_empty()))
                .collect();
        lines.insert(0, Line::default());
        lines
    }

    /// 展示的图排成的行：读到了本地、终端画得了的，记号那一行加垫着的空行（`picture.rs`）；别的是 `None`。最高照终端高的一半。
    fn picture(&self, shown: &crate::core::Shown, row: &Row) -> Option<Vec<Line<'static>>> {
        // 照 `path` 读（核心 SW-1）；改过、没了的不画图。
        let crate::shown_files::Found::Here(path) = crate::shown_files::find(shown) else {
            return None;
        };
        let key = format!(
            "{}@{}",
            shown.path,
            shown.modified.as_deref().unwrap_or_default()
        );
        let title = shown.title.as_deref().unwrap_or(&shown.name);
        let label = format!("{} {title}", self.config.text.sent.image);
        let max_rows = (self.height / 2).max(3);
        self.media.pictures.borrow_mut().lines(
            (&key, &path),
            (row.content_x, self.width, max_rows),
            &label,
        )
    }

    fn ctx(&self, transcript: &Transcript) -> Ctx<'_> {
        Ctx {
            config: self.config,
            human: self.human,
            indent: String::new(),
            // 每行前面有两格槽：照终端界面，内容的宽不算它（不然每行多出两列被切掉：表格没了右框线、长段落行尾丢字，排期第 32 条）。
            width: self.width.saturating_sub(2),
            hover: None,
            frame: self.frame,
            md: &self.media.md,
            figures: &self.media.figures,
            cards: &self.media.cards,
            diagrams: &self.media.diagrams,
            writing: transcript.writing().map(|e| e.id),
            screen_rows: self.height,
            replaced: transcript.replaced_shown(),
            sessions: &[],
            board: Some(self.board),
            speaker: self.speaker,
            shell: true,
        }
    }
}

/// 时间线里点开的一步（设置里思考照展开、点开的工具）：终端界面整块铺底色，shell 里不铺（2026-12-04 主人：「在 tui 里有背景所以没事，
/// 但是在终端集成里有些违和」，展开的思考左边没有线、上下空着）。点开的那一步，图标在引子里（缩进、两格槽之后那一格），内容行的
/// 引子是空白：空白的引子换成和步与步之间、预览一样的暗色竖线，标题行（引子是图标）不动。只为铺底色垫的空行（紧跟标题的、
/// 这一块最后的）不要，不然和步与步之间那一行竖线叠成两行；段落之间的空行留着、带竖线，同预览。
fn railed(rows: Vec<Row>, ctx: &Ctx) -> Vec<Row> {
    use ratatui::text::Span;
    let blank = |row: &Row| row.line.spans.iter().all(|s| s.content.trim().is_empty());
    // 引子那一格有字的是标题（图标）。
    let header = |row: &Row| {
        row.shade
            && row
                .line
                .spans
                .get(2)
                .is_some_and(|s| !s.content.trim().is_empty())
    };
    // 垫的：这一块里紧跟标题（或块头）的、紧挨块尾（或下一步标题）的空行。
    let padding: Vec<bool> = (0..rows.len())
        .map(|i| {
            let row = &rows[i];
            let before = i.checked_sub(1).map(|b| &rows[b]);
            let after = rows.get(i + 1);
            row.shade
                && blank(row)
                && (before.is_none_or(|b| !b.shade || header(b))
                    || after.is_none_or(|a| !a.shade || header(a)))
        })
        .collect();
    rows.into_iter()
        .zip(padding)
        .filter(|(_, padding)| !padding)
        .map(|(mut row, _)| {
            if row.shade
                && let Some(lead) = row.line.spans.get_mut(2)
                && lead.content.trim().is_empty()
                && lead.content.len() >= 2
            {
                let rest = lead.content[2..].to_string();
                *lead = Span::styled(
                    format!("{} {rest}", ctx.config.timeline.line),
                    crate::theme::dim(),
                );
            }
            row
        })
        .collect()
}

/// 卡片那一行指着的展示的文件路径：找不到那一条的（行没带指向）照这一轮最后一张卡片。
fn shown_path(transcript: &Transcript, target: Option<crate::ui::rows::Target>) -> Option<String> {
    let at = match target {
        Some(crate::ui::rows::Target::Entry(i)) => transcript.entries.get(i),
        _ => transcript.entries.iter().rev().find(|e| e.shown.is_some()),
    }?;
    at.shown.as_ref().map(|s| s.path.clone())
}

#[cfg(test)]
mod tests;
