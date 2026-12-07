//! 子代理状态行（蓝图 `tui.md`「后台命令、子代理和侧边栏」第 6 条，设计 13 第七节，照 Claude Code）：
//! 框下面那一行下面空一行，`● 主会话`，每个子代理一行 `○ 名字  正在做什么…  token · 用时`。照主会话的任务表：
//! 在跑的，加上正在看的那个（报完了也留着，写它怎么结束的，「切进子会话」第 5 条）。正在看的那个会话实心圆，别的空心；
//! 子代理自己又派了的，名字后面暗色写 `（+N）`；切进了哪个会话，从主会话到它这一路展开，路上每个会话派的挂在它底下，连线
//! `└` 落在上一层那个圆的那一列（「切进子会话」第 6 条，2026-12-06 主人，`jobs/tree.rs`）。焦点在这一块时，那一行前面品红的
//! `❯ `、字照常的颜色，别的行暗。

use std::time::Instant;

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use unicode_width::UnicodeWidthStr;

use super::rows::clip;
use crate::app::{Screen, Seen};
use crate::config::Config;
use crate::jobs::tree::Row;
use crate::jobs::{Job, JobState};
use crate::{meter, theme};

/// 看的这一边：正在看哪个会话、每个子代理自己又派了几个在跑的、鼠标和焦点在哪一行。
#[derive(Clone, Copy)]
pub struct Tree<'a> {
    /// 正在看的子会话；看着主会话是 `None`。
    pub viewing: Option<&'a str>,
    /// 子会话自己又派了几个在跑的子代理。
    pub nested: &'a dyn Fn(&str) -> usize,
    /// 鼠标悬停的第几行（第 0 行是空行）。
    pub hover: Option<usize>,
    /// 焦点在第几行：0 是主会话，1 起是子代理（2026-09-30 项目主人：主会话那一行原来选不中，切不回去）。
    pub focus: Option<usize>,
    /// 露着的那一截从列着的第几个子代理起（`Seen::agents_top`，2026-12-07）。
    pub top: usize,
}

/// 这一块占几行（连上面的空行）；没有列着的子代理是 0。
pub fn height(count: usize, most: usize) -> u16 {
    if count == 0 {
        return 0;
    }
    u16::try_from(2 + count.min(most) + usize::from(count > most)).unwrap_or(u16::MAX)
}

/// 每一行：空行、主会话、子代理（露着的那一截；名字、正在做什么各对齐成一列，用时和 token 靠右）、收起来的。
pub fn lines(
    agents: &[Row],
    config: &Config,
    width: u16,
    most: usize,
    tree: &Tree,
    now: Instant,
) -> Vec<Line<'static>> {
    let words = &config.text.jobs;
    let (hover, focus) = (tree.hover, tree.focus);
    // 第 `row` 行（第 0 行是空行）、焦点停的第 `stop` 行的字：焦点所在的照常的颜色；悬停的亮一档；焦点不在这一块时
    // 正在看的那一行照常；别的暗（2026-09-30 项目主人：原来焦点那一行整行品红）。露着的跟着焦点滚（2026-12-07），
    // 画在第几行和焦点停的第几行不再是同一个数。
    let style = |row: usize, stop: usize, viewed: bool| {
        if focus == Some(stop) {
            Style::new()
        } else if hover == Some(row) {
            theme::hover()
        } else if viewed && focus.is_none() {
            Style::new()
        } else {
            theme::dim()
        }
    };
    // 每行前面两格：焦点所在的那一行写品红的 `❯ `。
    let lead = |stop: usize, style: Style| {
        if focus == Some(stop) {
            Span::styled(crate::sheet::mark(|m| &m.pointer), theme::picked())
        } else {
            Span::styled("  ", style)
        }
    };
    let (on_mark, off_mark) = crate::sheet::read(|s| (s.marks.on.clone(), s.marks.off.clone()));
    let dot = |on: bool| {
        if on {
            on_mark.clone()
        } else {
            off_mark.clone()
        }
    };
    let main_style = style(1, 0, tree.viewing.is_none());
    let mut out = vec![
        Line::raw(""),
        Line::from(vec![
            lead(0, main_style),
            Span::styled(
                format!("{} {}", dot(tree.viewing.is_none()), words.main),
                main_style,
            ),
        ]),
    ];
    // 名字连着「（+N）」算宽，对齐成一列；fork 出来的名字前面接分叉记号（2026-10-26 项目主人）。展开了的（它派的挂在底下）
    // 不写「（+N）」。
    let label = |row: &Row| {
        let job = row.job;
        let nested = match job.session.as_deref() {
            Some(s) if !row.open => (tree.nested)(s),
            _ => 0,
        };
        let fork = if job.fork {
            config.icons.fork.as_str()
        } else {
            ""
        };
        // 没起名字的写「子代理 N」（`jobs/name.rs`，2026-12-07：原来名字空着，只剩一个「○」）。
        let name = row.name().text(&words.agent_nth);
        if nested > 0 {
            format!("{fork}{name}（+{nested}）")
        } else {
            format!("{fork}{name}")
        }
    };
    // 圆前面的缩进、连线连着名字算宽，对齐成一列。
    let head = |row: &Row| format!("{}{}", indent(row.depth), label(row));
    let name_w = agents.iter().map(|a| head(a).width()).max().unwrap_or(0);
    // 露出空行的不算（画的时候照它限过，`focus::agent_top`）。
    let top = tree.top.min(agents.len().saturating_sub(most));
    for (i, listed) in agents.iter().enumerate().skip(top).take(most) {
        let job = listed.job;
        let (row, stop) = (i - top + 2, i + 1);
        // token 不带「Σ」（2026-09-30 项目主人）；还是 0 的不写，只写用时（2026-10-26 项目主人）。
        let clock = meter::clock(job.elapsed(now).as_secs());
        let stats = if job.tokens == 0 {
            clock
        } else {
            format!("{}{}{clock}", meter::short(job.tokens), crate::sheet::sep())
        };
        let on = tree.viewing.is_some() && job.session.as_deref() == tree.viewing;
        let title = label(listed);
        let pad = name_w - head(listed).width();
        let name = format!(
            "{}{} {title}{}",
            indent(listed.depth),
            dot(on),
            " ".repeat(pad)
        );
        let room = usize::from(width).saturating_sub(2 + name.width() + 2 + stats.width() + 2);
        let what = if job.running() {
            job.doing.clone()
        } else {
            ended(job, config, now)
        };
        let doing = clip(&what, u16::try_from(room).unwrap_or(0));
        let pad = room.saturating_sub(doing.width()) + 2;
        let style = style(row, stop, on);
        out.push(Line::from(vec![
            lead(stop, style),
            Span::styled(format!("{name}  {doing}{}", " ".repeat(pad)), style),
            Span::styled(stats, style),
        ]));
    }
    if agents.len() > most {
        // 点不动、焦点不停（2026-12-07），一直暗。
        out.push(Line::from(vec![
            Span::styled("  ", theme::dim()),
            Span::styled(more(words, top, agents.len() - most - top), theme::dim()),
        ]));
    }
    out
}

/// 收起来的那一行：露着的上面藏了 `above` 个、下面藏了 `below` 个（2026-12-07：露着的跟着焦点滚，上面也会藏）。
/// 只有下面藏着的照原来写「还有 N 个」。
fn more(words: &crate::config::JobTexts, above: usize, below: usize) -> String {
    match (above, below) {
        (0, below) => words.more.replace("{count}", &below.to_string()),
        (above, 0) => words.more_above.replace("{count}", &above.to_string()),
        (above, below) => words
            .more_both
            .replace("{above}", &above.to_string())
            .replace("{below}", &below.to_string()),
    }
}

/// 第 `depth` 层的圆前面：主会话派的不缩；往下一层，连线 `└` 落在上一层那个圆的那一列，再往后两格是圆。缩进最多三层，
/// 更深的连线后面写第几层（同 LiteMiyu，2026-12-06）。
fn indent(depth: usize) -> String {
    let branch = crate::sheet::mark(|m| &m.branch);
    match depth {
        0 => String::new(),
        1..=3 => format!("{}{branch} ", "  ".repeat(depth - 1)),
        _ => format!("{}{branch}{} ", "  ".repeat(2), depth + 1),
    }
}

/// 报完了还列着的（正在看它）：正在做什么那一列写它怎么结束的，照面板的写法去掉括号；完成的只写「完成」，用时在右边。
fn ended(job: &Job, config: &Config, now: Instant) -> String {
    if job.state == JobState::Done {
        return config.text.jobs.finished.clone();
    }
    let (state, _) = super::background::state(job, config, now);
    state.trim_matches(['（', '）']).to_string()
}

/// 画这一块：照主会话的任务表（`App::listed_agents`）。
pub fn draw(frame: &mut Frame, area: Rect, seen: &Seen, screen: &Screen) {
    if area.height == 0 {
        return;
    }
    let most = seen.config.layout.agent_rows;
    let nested = |session: &str| seen.talk.nested_agents(session);
    let tree = Tree {
        viewing: seen.talk.viewing(),
        nested: &nested,
        // 抽屉开着时这几行点不动，也不亮（2026-12-07，`app/jobs.rs`）：抽屉是在指针停在这里时开的，记着的那一行不算。
        hover: screen.agents_hover.filter(|_| !seen.talk.drawers.open()),
        focus: match seen.focus() {
            crate::focus::Focus::Agent(i) => Some(i),
            _ => None,
        },
        top: seen.agents_top(),
    };
    let agents = seen.talk.listed_agents();
    let lines = lines(
        &agents,
        seen.config,
        area.width,
        most,
        &tree,
        Instant::now(),
    );
    frame.render_widget(Paragraph::new(lines), area);
}

#[cfg(test)]
mod tests;
