//! 正文区的视口和鼠标：滚到哪了、悬在哪、选了哪一段、点了哪一行。
//!
//! - 没滚过时跟着最新的走；滚过以后钉在那里，新来的字不会把看着的地方挤走。
//! - 点开、收起时，被点的那一行留在原来的屏幕位置，展开的内容往下长（设计稿「思考的输出」）。
//! - 拖着选字，松开复制并留着选区，Ctrl+C 仍可复制；复制的字不带行首的竖线和缩进（`13-终端界面.md` 第六节）。

use std::collections::HashSet;

use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use crate::transcript::{Entry, Kind};
use crate::ui::row_cache::Rows;
use crate::ui::rows::Target;

/// 滚轮一格翻几行。
const WHEEL: usize = 3;

/// 选区的一头：第几行（全部行里的）、正文区里第几列。
pub type Point = (usize, u16);

/// 鼠标在正文上做完一件事以后，要外面做的。
#[derive(Debug, PartialEq, Eq)]
pub enum BodyAction {
    /// 什么都不用做。
    None,
    /// 选区完成，请外面复制已展开的原文。
    Copy(String),
    /// 展开或收起这一样。
    Toggle(Target),
    /// 用系统的打开方式开这个地址。
    Open(String),
}

/// 正文区的状态。可以复制一份：画的时候在副本上试算视口（`ui/body/keep.rs`）。
#[derive(Debug, Default, Clone)]
pub struct BodyView {
    /// 第一行露出的是第几行；`None` 是跟着最新的。
    pub top: Option<usize>,
    /// 下一帧要把这一样的第一行放在屏幕的这一行（点开、收起时不让它跳）。
    pub anchor: Option<(Target, u16)>,
    /// 鼠标悬在哪一样上。
    pub hover: Option<Target>,
    /// 鼠标悬在哪个链接上。
    pub hover_link: Option<String>,
    /// 指针最后停在哪一格（屏幕坐标）：翻页、出字以后照它重算悬停（`body_view/hover.rs`）。
    pointer: Option<(u16, u16)>,
    /// 上一帧第一行露出的是第几行。
    pub first: usize,
    /// `/jump` 跳到的那一条（条目编号）和亮到几时：它的竖线亮一下（「跳到说过的话」第 3 条）。
    pub flash: Option<(u64, std::time::Instant)>,
    /// 上一帧画出来的第一行就是正文最上面那一行「正在读更早的…」（[`BodyView::older_on_top`]）：露进视口了，该要更早的一页。
    pub older_shown: bool,
    /// 按过 Ctrl+L：清屏那一刻一共有几行。最底下至少滚到这里，所以清过的视口是空的，往回滚内容还在。
    pub cleared_at: Option<usize>,
    /// 跟着最新的时，视口底边至少露到第几行（不含）：只往下走、不往回退，内容变短时看着的行不掉下来；
    /// 记底边不记第一行，视口变高变矮时贴着底边走，不留空白（`tui.md`「正文」第 1 条）。
    pub floor_end: usize,
    /// 下一帧视口长高（一轮结束，运行状态行那一块收起）时不往下落，见 [`BodyView::hold`]。
    pub hold: bool,
    /// 这一轮还在跑（画之前由正文区填上）：中途收起的一段（后面插进了答问题这类信息）不留空档，见 `ui/body.rs` 的
    /// `shrunk_for_insert`（发版前 check 45）。
    pub live: bool,
    /// 还算在看的那段正文：编号、第一行是第几行。画之前由正文区填上；长过视口时停在它的开头（`tui.md`「正文」第 1 条）。
    pub reading: Option<(u64, usize)>,
    /// 上一帧最新的那段回答（在写的、写完了后面只有收尾那一行的）：编号、第一行是第几行。写完了的那段，上一帧开头还露着
    /// 才算在看：后到的图、卡片把它撑高时停住，一口气整段到的、补发来的照旧跟着最新的。
    pub latest: Option<(u64, usize)>,
    /// 已经停过的那段正文的编号：一段只停一次，人滚回底以后不再停。
    pub paused: Option<u64>,
    /// 现在钉着的地方是替人停的（不是人滚的）：她开始下一步时放开，见 [`BodyView::resume`]。
    pub auto: bool,
    /// 最后一次跟着最新的时一共有几行：离开底部以后多出来的，回到底部的按钮变成强调色（`ui/bottom_button.rs`）。
    pub seen_end: usize,
    /// 上一帧的全部行（引用按条缓存的那一份，不复制）。
    pub rows: Rows,
    /// 上一帧正文区的位置。
    pub area: Rect,
    /// 选中的一段，两头照拖的先后；画和复制时再排前后。
    pub select: Option<(Point, Point)>,
    /// 按下左键的地方；松开时没拖过就算点了一下。
    press: Option<Point>,
    /// 前面拼进了更早的一页，下一帧照条目编号找回原来的位置（[`BodyView::pin_top`]）。
    pub pinned: Option<Pinned>,
    /// 指针停在滚动条那一列上（`scrollbar.rs`）：滚动条露出来、指针变手。平时藏着（2026-10-23 项目主人）。
    pub bar_hover: bool,
    /// 滚动条在哪一列：正文这一栏最右边，贴着侧边栏的竖线、没有侧边栏的贴着窗口右边（2026-10-23 项目主人：原来贴着输入框
    /// 右边，不合理）；还没画过的照正文区最右一列。
    pub bar_x: Option<u16>,
    /// 正抓着滚动条拖：抓的是滑块往下第几格（带小数）。
    bar_grab: Option<f64>,
    /// 这一个鼠标事件按像素算的第几行（带小数，`pixel_mouse.rs`）；按格报的是 `None`，照那一格当中算。
    pub pixel_y: Option<f64>,
    /// 抽屉往下滑了几行（`slide.rs`）。
    pub slide: slide::Slide,
}

/// 拼更早的一页以前记下的位置：条目编号、往下第几行（可以是负的：在它上面的空行）。
#[derive(Debug, Clone, Copy, Default)]
pub struct Pinned {
    /// 视口第一行（滚过的才记）。
    pub top: Option<(u64, isize)>,
    /// 清屏那一行（`cleared_at`）的前一行。
    pub cleared: Option<(u64, isize)>,
}

impl BodyView {
    /// 这个会话停放起来了（施工 LW-20）：上一帧的行只留几何（[`Rows::shed`]），选中的一段放开（它指着的行不在了）。
    /// 视口停在哪、底边到哪这些照旧留着，切回来时照它们换算。
    pub fn park(&mut self) {
        self.rows.shed();
        self.select = None;
    }

    /// 处理一个落在正文区上（或者从正文区开始拖）的鼠标事件。
    pub fn mouse(&mut self, event: MouseEvent) -> BodyAction {
        if self.bar_mouse(event) {
            return BodyAction::None;
        }
        let at = self.point(event.column, event.row);
        match event.kind {
            MouseEventKind::Moved => {
                self.pointer = Some((event.column, event.row));
                self.rehover();
            }
            MouseEventKind::Down(MouseButton::Left) => {
                self.press = at;
                self.select = None;
            }
            MouseEventKind::Drag(MouseButton::Left) => {
                // 拖出正文区的上下边，跟着滚一行。
                if event.row < self.area.y {
                    self.scroll_to(self.first.saturating_sub(1));
                } else if event.row >= self.area.bottom() {
                    self.scroll_to(self.first + 1);
                }
                if let (Some(press), Some(head)) =
                    (self.press, self.clamped(event.column, event.row))
                {
                    self.select = Some((press, head)).filter(|(a, b)| a != b);
                }
            }
            MouseEventKind::Up(MouseButton::Left) => {
                let press = self.press.take();
                // 拖过的：松开复制原文，保留选区；空白和装饰不覆盖剪贴板。
                if press.is_some() && self.select.is_some() {
                    let text = self.selected_text();
                    return if text.is_empty() {
                        BodyAction::None
                    } else {
                        BodyAction::Copy(text)
                    };
                }
                // 点在链接上：开它，不展开收起。
                if let Some(url) = press.and_then(|p| self.link_at(p)) {
                    return BodyAction::Open(url);
                }
                let target = press.and_then(|(r, c)| self.target_at(r, c));
                if let Some(target) = target {
                    // 这一样的第一行在屏幕上的位置；滚出上边的，算在第一行。
                    let above = self.first_row_of(target).saturating_sub(self.first);
                    let y = self.area.y + u16::try_from(above).unwrap_or(0);
                    self.anchor = Some((target, y));
                    return BodyAction::Toggle(target);
                }
            }
            MouseEventKind::ScrollUp => self.scroll_by(true, WHEEL),
            MouseEventKind::ScrollDown => self.scroll_by(false, WHEEL),
            _ => {}
        }
        BodyAction::None
    }

    /// 选中的字：不带行首的槽和引子；折下来的行接回上一行，只在原文换行的地方换行；布局行尾空白去掉，展开原文的空白保留。
    pub fn selected_text(&self) -> String {
        let Some((a, b)) = self.select else {
            return String::new();
        };
        let (start, end) = if a <= b { (a, b) } else { (b, a) };
        // 每行记住最后一次展开的原文到哪里，不能把原文末尾的空格、换行当布局空白删掉。
        let mut lines: Vec<(String, usize)> = Vec::new();
        let mut copied = HashSet::new();
        for r in start.0..=end.0 {
            let Some(row) = self.rows.get(r).filter(|row| row.copy) else {
                continue;
            };
            let from = if r == start.0 { start.1 } else { 0 };
            let to = if r == end.0 { end.1 + 1 } else { u16::MAX };
            let from = from.saturating_sub(row.content_x);
            let to = to.saturating_sub(row.content_x);
            let mut piece = String::new();
            let mut protected = 0;
            let mut at = from;
            let plain = row.plain();
            for block in row.copy_blocks() {
                let (s, e) = block.cols;
                if from >= e || to <= s {
                    continue;
                }
                piece.push_str(&slice(&plain, at, s.max(at)));
                if copied.insert(block.id) {
                    piece.push_str(&block.text);
                    protected = piece.len();
                }
                at = e.min(to);
            }
            piece.push_str(&slice(&plain, at, to));
            match lines.last_mut() {
                Some((last, end)) if row.joined => {
                    if protected > 0 {
                        *end = last.len() + protected;
                    }
                    last.push_str(&piece);
                }
                _ => lines.push((piece, protected)),
            }
        }
        lines
            .iter()
            .map(|(line, end)| format!("{}{}", &line[..*end], line[*end..].trim_end()))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// 第 `row` 行里选中的列 `[起, 止)`，正文区里的列；这一行没选中是 `None`。
    pub fn selected_cols(&self, row: usize) -> Option<(u16, u16)> {
        let (a, b) = self.select?;
        let (start, end) = if a <= b { (a, b) } else { (b, a) };
        if row < start.0 || row > end.0 {
            return None;
        }
        let content_x = self.rows.get(row)?.content_x;
        let from = if row == start.0 { start.1 } else { 0 }.max(content_x);
        let to = if row == end.0 {
            end.1 + 1
        } else {
            self.area.width
        };
        (from < to).then_some((from, to))
    }

    /// 发出一句话、执行一条命令时：滚上去看过的回到最底下、跟着最新的。不动 `floor_end`：本来就跟着的照旧只往下走，
    /// 不因为发了一句话往回跳（撤销后底下空着的那一截，由新的字填上）。
    pub fn follow(&mut self) {
        self.top = None;
        self.auto = false;
        self.slide.by = 0;
    }

    /// `/jump`：第 `row` 行顶到视口第一行，停在那里不跟着新的字走（和 `PgUp` 翻上去一样）；条目 `id` 的竖线亮到
    /// `until`（「跳到说过的话」第 3 条）。
    pub fn jump_to(&mut self, row: usize, id: u64, until: std::time::Instant) {
        self.scroll_to(row);
        self.flash = Some((id, until));
    }

    /// 她开始下一步（思考、调工具）：长正文替人停着的，回到最底下接着跟；人自己滚上去的不动（`tui.md`「正文」第 1 条）。
    pub fn resume(&mut self) {
        if self.auto {
            self.follow();
        }
    }

    /// 一轮结束：放开「只往下走」一次，思考、工具收起留下的空白由上面的行补满（`tui.md`「正文」第 1 条）。
    /// 照这一帧排好的行看：视口从第一行起，第一行归正文最上面那一行「正在读更早的…」。只照画出来的行算：最新一页的
    /// 推送跨了一帧时，上一帧画的是半页（放得下、从顶上起），那时还没有那一行，不能当它露出来了。
    pub fn older_on_top(rows: &Rows, first: usize, entries: &[Entry]) -> bool {
        first == 0
            && rows
                .entry_at(0)
                .and_then(|i| entries.get(i))
                .is_some_and(|e| e.kind == Kind::Older)
    }

    pub fn settle(&mut self) {
        self.floor_end = 0;
    }

    /// 一轮结束、开着「限制工具时间线滚动区域」：运行状态行那一块收起、视口长高的那几行空着，
    /// 不贴着底边往下落，顶出屏幕的行不回来（`tui.md`「正文」第 1 条）。只管下一帧。
    pub fn hold(&mut self) {
        self.hold = true;
    }

    /// 正文前面要拼进更早的一页（老会话按页读，`tui.md`「会话列表」第 5 条「按页读」）：照行号记的位置换成「哪一条
    /// 往下第几行」，拼好了下一帧照编号找回来（[`BodyView::unpin`]）。跟着最新的不记，照旧跟着。露在最上面的是那一行
    /// 「正在读更早的…」的，它要去掉，钉它下面那一条。上一帧的行、悬停、选区照的是拼之前的排法，都不要了。
    pub fn pin_top(&mut self, entries: &[Entry]) {
        let mark = |row: usize| {
            let first = self.rows.entry_at(row)?;
            let i = (first..entries.len())
                .find(|&i| entries[i].kind != Kind::Older && self.rows.start_of(i).is_some())?;
            let start = self.rows.start_of(i)?;
            Some((entries[i].id, row as isize - start as isize))
        };
        let top = self.top.and_then(|_| mark(self.first));
        let cleared = self
            .cleared_at
            .filter(|&at| at > 0)
            .and_then(|at| mark(at - 1));
        self.pinned = Some(Pinned { top, cleared });
        self.rows = Rows::default();
        self.older_shown = false;
        self.hover = None;
        self.anchor = None;
        self.select = None;
        self.press = None;
        self.floor_end = 0;
    }

    /// 拼好以后头一帧：照编号找回 [`BodyView::pin_top`] 记下的位置。`start` 交回第几条从第几行起。
    pub fn unpin(
        &mut self,
        pinned: Pinned,
        entries: &[Entry],
        start: impl Fn(usize) -> Option<usize>,
    ) {
        let find = |(id, offset): (u64, isize)| {
            let i = entries.iter().position(|e| e.id == id)?;
            let row = start(i)? as isize + offset;
            Some(usize::try_from(row).unwrap_or(0))
        };
        if let Some(top) = pinned.top.and_then(find) {
            self.top = Some(top);
        }
        if let Some(row) = pinned.cleared.and_then(find) {
            self.cleared_at = Some(row + 1);
        }
    }

    /// Ctrl+L：把视口顶空，往回滚内容还在（照旧版）。新的字从空着的视口顶上往下长：
    /// 清屏那一行就是新的顶（画的时候照 `cleared_at` 定），不用再记底边。
    pub fn clear(&mut self) {
        self.top = None;
        self.floor_end = 0;
        // 末尾转着的那几行不算（等第一个字时有，过一会儿就没了）：算进去的话，后来的字落在新的一屏外面，整块空白
        // （2026-10-15，`/clear` 开轮和清空之间画过一帧时）。
        self.cleared_at = Some(self.rows.content_len());
        // 清掉的就是看过的：最新那段回答记成停过，不再「停在开头」把它拉回来（2026-10-16 项目主人报：回答一屏放得下、
        // 没停过时，第一下 Ctrl+L 被停回回答的开头，回答和收尾行留着，再按一次才清干净）。
        if let Some((id, _)) = self.latest {
            self.paused = Some(id);
        }
    }

    /// PgUp、PgDn：往上、往下翻半屏（`tui.md`「按键」）。翻到底由画的时候改回跟着最新的。
    pub fn page(&mut self, down: bool) {
        let step = usize::from((self.area.height / 2).max(1));
        self.scroll_by(!down, step);
    }

    /// 这一帧的滚动条：内容放不下才有，画在正文区最右一列。
    pub fn bar(&self) -> Option<crate::scrollbar::Bar> {
        crate::scrollbar::Bar::new(self.rows.len(), self.area.height, self.first)
    }

    /// 正抓着滚动条拖（滑块照粗的画）。
    pub fn bar_held(&self) -> bool {
        self.bar_grab.is_some()
    }

    /// 滚动条那一列的鼠标（2026-10-22 项目主人照 Pi 要的：能拖、能点）：悬停变粗；按在滑块上拖着滚，按在轨道别处滑块
    /// 中间跳过去、接着能拖；松开放手。拿了交回 `true`，别的照正文办。
    fn bar_mouse(&mut self, event: MouseEvent) -> bool {
        let bar = self.bar();
        let a = self.area;
        let on = bar.is_some() && self.on_bar_column(event.column, event.row);
        // 不用 `clamp`：正文区被挤成 0 行高（`y = 1, h = 0`）时下界大过上界，`clamp` 当场 panic（审计 2026-11-28 第 8 条）；
        // 先压上界再抬下界，0 行高的算第 0 行。
        let y = event.row.min(a.bottom().saturating_sub(1)).max(a.y) - a.y;
        // 带小数的第几行：按像素报的照像素，按格报的照那一格当中。
        let yf = self
            .pixel_y
            .take()
            .map_or(f64::from(y) + 0.5, |py| py - f64::from(a.y));
        match (event.kind, bar) {
            (MouseEventKind::Moved, _) => {
                self.bar_hover = on;
                on
            }
            (MouseEventKind::Down(MouseButton::Left), Some(bar)) if on => {
                let grab = if bar.holds(y) {
                    yf - bar.start
                } else {
                    bar.len / 2.0
                };
                self.bar_grab = Some(grab);
                self.scroll_to(bar.first_at(yf, grab));
                true
            }
            (MouseEventKind::Drag(MouseButton::Left), Some(bar)) if self.bar_grab.is_some() => {
                self.scroll_to(bar.first_at(yf, self.bar_grab.unwrap_or(0.0)));
                true
            }
            (MouseEventKind::Up(MouseButton::Left), _) if self.bar_grab.is_some() => {
                self.bar_grab = None;
                true
            }
            _ => false,
        }
    }

    /// 滚动条在第几列。
    pub fn bar_column(&self) -> u16 {
        self.bar_x
            .unwrap_or_else(|| self.area.right().saturating_sub(1))
    }

    /// `(x, y)` 落在滚动条那一列、正文的那几行上（正文区外面那一列的鼠标也归正文，`app/mouse.rs`）。
    pub fn on_bar_column(&self, x: u16, y: u16) -> bool {
        x == self.bar_column() && (self.area.y..self.area.bottom()).contains(&y)
    }

    fn scroll_to(&mut self, first: usize) {
        self.top = Some(first);
        self.auto = false;
    }

    /// 点在第 `r` 行第 `col` 列开关什么：字右边的空白（没有字的行整行）照 `blank`，别的照 `target`（「时间线」第 17a 条）。
    fn target_at(&self, r: usize, col: u16) -> Option<Target> {
        let row = self.rows.get(r)?;
        let plain = row.plain();
        let text = u16::try_from(UnicodeWidthStr::width(plain.trim_end())).unwrap_or(u16::MAX);
        let blank = plain.trim().is_empty() || col >= row.content_x.saturating_add(text);
        match row.blank {
            Some(target) if blank => Some(target),
            _ => row.target,
        }
    }

    /// 这一格上的链接。
    fn link_at(&self, (r, col): Point) -> Option<String> {
        let row = self.rows.get(r)?;
        let x = col.checked_sub(row.content_x)?;
        row.links()
            .iter()
            .find(|(from, to, _)| (*from..*to).contains(&x))
            .map(|(_, _, url)| url.clone())
    }

    fn first_row_of(&self, target: Target) -> usize {
        self.rows.row_of(target).unwrap_or(self.first)
    }

    /// 选区（连同按下还没拖的那一点）盖到的行（施工 LW-22）：复制要读，这几行所在的条目不放掉、没有行的先排出来。
    pub fn held(&self) -> Option<std::ops::Range<usize>> {
        let ends = self.select.map(|(a, b)| [a.0, b.0]).into_iter().flatten();
        let rows: Vec<usize> = ends.chain(self.press.map(|p| p.0)).collect();
        Some(*rows.iter().min()?..rows.iter().max()? + 1)
    }

    /// 屏幕坐标对应的行和列；不在正文区里的是 `None`。
    fn point(&self, column: u16, row: u16) -> Option<Point> {
        let a = self.area;
        let inside = column >= a.x && column < a.right() && row >= a.y && row < a.bottom();
        inside
            .then(|| (self.first + usize::from(row - a.y), column - a.x))
            .filter(|(r, _)| *r < self.rows.len())
    }

    /// 同上，出了正文区的贴到最近的边上（拖选时用）。
    fn clamped(&self, column: u16, row: u16) -> Option<Point> {
        let a = self.area;
        if a.height == 0 || self.rows.is_empty() {
            return None;
        }
        let row = row.clamp(a.y, a.bottom() - 1);
        // 0 列宽时 `clamp(x, x - 1)` 同样 panic（同上），照上面先压后抬。
        let column = column.min(a.right().saturating_sub(1)).max(a.x);
        let r = (self.first + usize::from(row - a.y)).min(self.rows.len() - 1);
        Some((r, column - a.x))
    }
}

/// 一行字里第 `[from, to)` 列的那一段，按显示宽度；宽字只要起点落在里面就算。照字素簇算列，和排版、画面一样
/// （review C2，2026-10-11：原来逐字符算，`⚠️`、带 ZWJ 的 emoji 算窄了，后面复制出来的字错位）。
pub(crate) fn slice(text: &str, from: u16, to: u16) -> String {
    let mut col = 0u16;
    let mut out = String::new();
    for g in text.graphemes(true) {
        if col >= from && col < to {
            out.push_str(g);
        }
        col = col.saturating_add(u16::try_from(g.width()).unwrap_or(0));
    }
    out
}

mod hover;
mod slide;

#[cfg(test)]
mod tests;
