//! 输入框下面那一行：左边权限级别和模型，右边临时的状态和用量。

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use unicode_width::UnicodeWidthStr;

use crate::app::{Screen, Seen};
use crate::config::slots::{FOOTER_LEFT, Slot, arrange};
use crate::focus::{Button, Focus};
use crate::theme;
use crate::transcript::Link;
use crate::ui::usage_cell::{self, Hit};
use crate::ui::widget::Spot;

/// 左右两段之间至少空几列。
const GAP: usize = 2;

/// 画那一行。左边 `▣ 开放权限 · deepseek-flash deepseek`；右边是上下文 `8.5k/99.5k(8.5%)` · 累计 `Σ24.6k(C47%)` · 花费，
/// 还不知道的那一格不写。有后台命令在跑时，中间的空当正中是后台按钮（`tui.md`「后台命令、子代理和侧边栏」第 1 条）；
/// 返回按钮的位置。
///
/// 一行放不下时，右边的格子照顺序往下丢，上下文留到最后（`13-终端界面.md` 第八节）：左右两段不许叠在一起，
/// 叠上以后宽字被盖掉一半，下一帧会留下残字。按钮留到最后。
pub fn draw(
    frame: &mut Frame,
    area: Rect,
    seen: &Seen,
    screen: &Screen,
    spin: usize,
) -> (Rect, Vec<Spot>, Hits) {
    let none = Rect::new(area.x, area.y, 0, 0);
    // 指针停在正文的链接上：这一行换成它的地址（W-1318，2026-12-03 项目主人：链接只写标题，点之前要看得到指向哪里），
    // 放不下的截掉后面；挪开了照旧。
    if let Some(url) = hovered_link(screen) {
        let shown = crate::cells::clip(&unmasked(&visible_url(url)), usize::from(area.width));
        frame.render_widget(Paragraph::new(Line::styled(shown, theme::dim())), area);
        return (none, Vec::new(), Hits::default());
    }
    let focus = seen.focus();
    let count = seen.talk.board.shells_running();
    let button = (count > 0).then(|| {
        seen.config
            .text
            .jobs
            .button
            .replace("{count}", &count.to_string())
    });
    let button_w = button.as_ref().map_or(0, |b| b.width() + GAP);
    // 右段：包的块、自动朗读、用量那一格，照配置排（`footer/right.rs`）。
    let (cells, owners) = right::cells(seen, screen, spin);
    let widths: Vec<usize> = cells
        .iter()
        .map(|p| p.spans.iter().map(Span::width).sum())
        .collect();
    let cells_meta: Vec<Meta> = cells.iter().map(|p| (p.tight, p.hit)).collect();
    let (left, right, kept) = split(
        [
            left(seen, Model::Full, true),
            left(seen, Model::Short, true),
            left(seen, Model::Short, false),
            left(seen, Model::Bare, false),
        ],
        cells,
        button_w,
        area.width,
    );
    frame.render_widget(Paragraph::new(left.clone()), area);
    let right_w = right.width();
    frame.render_widget(Paragraph::new(right.right_aligned()), area);
    let (spots, hits) = right::spots(area, right_w, (&cells_meta, &widths, &kept), &owners);
    let Some(button) = button else {
        return (none, spots, hits);
    };
    let Some(x) = middle(
        left.width(),
        right_w,
        button.width(),
        usize::from(area.width),
    ) else {
        return (none, spots, hits);
    };
    let at = Rect::new(
        area.x + u16::try_from(x).unwrap_or(0),
        area.y,
        u16::try_from(button.width()).unwrap_or(0),
        1,
    );
    let style = button_style(screen, at, focus == Focus::Footer(Button::Background));
    frame.render_widget(Paragraph::new(Line::styled(button, style)), at);
    (at, spots, hits)
}

/// 用量那一格（点了开 `/context`）、「压缩」（点了同 `/compact`）在哪；没画的是空的。
#[derive(Debug, Clone, Copy, Default)]
pub struct Hits {
    pub usage: Rect,
    pub compact: Rect,
}

/// 指针停在正文的哪个链接上；界面自己挂的地址（展示的卡片、语音条）不算。
fn hovered_link(screen: &Screen) -> Option<&str> {
    screen
        .view
        .hover_link
        .as_deref()
        .filter(|url| !super::body::internal_link(url))
}

/// 底栏写的地址：地址是模型写的，控制字符、换行、零宽字符、左右方向控制符、看不见的填充字照原样画会弄乱终端，或者让看到
/// 的主机名和真的不一样（lite2 12-03 提，同 LiteMiyu）；这些字写成 `%XX`（照 UTF-8 的字节），别的照原样。
pub(super) fn visible_url(url: &str) -> String {
    let hidden = |c: char| {
        c.is_control()
            || matches!(
                c,
                '\u{00AD}'
                    | '\u{034F}'
                    | '\u{061C}'
                    | '\u{115F}'
                    | '\u{1160}'
                    | '\u{180E}'
                    | '\u{200B}'..='\u{200F}'
                    | '\u{2028}'..='\u{202E}'
                    | '\u{2060}'..='\u{2069}'
                    | '\u{3164}'
                    | '\u{FE00}'..='\u{FE0F}'
                    | '\u{FEFF}'
                    | '\u{FFA0}'
                    | '\u{E0000}'..='\u{E007F}'
            )
    };
    let mut out = String::with_capacity(url.len());
    for c in url.chars() {
        if hidden(c) {
            let mut bytes = [0; 4];
            for b in c.encode_utf8(&mut bytes).bytes() {
                out.push_str(&format!("%{b:02X}"));
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// `http(s)` 地址的主机那一段（`://` 后到第一个 `/`、`?`、`#` 以前）带 `@` 的，最后一个 `@` 以前换成 `…`：
/// `https://good.example很长一串@evil.example` 截掉后面以后屏幕上只剩看着可信的前半截（lite2 12-03 定，同 LiteMiyu）。不管
/// 放不放得下都换；只管显示，打开的地址不变；路径里的 `@`、别的协议不动。
pub(super) fn unmasked(url: &str) -> String {
    let Some(rest) = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
    else {
        return url.to_string();
    };
    let scheme = &url[..url.len() - rest.len()];
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    match rest[..end].rfind('@') {
        Some(at) => format!("{scheme}{}{}", crate::sheet::ellipsis(), &rest[at..]),
        None => url.to_string(),
    }
}

/// 指针停在用量那一格的哪一截上（照上一帧的位置）。
fn hovered(screen: &Screen) -> Option<Hit> {
    let p = screen.pointer?;
    if screen.areas.compact.contains(p) {
        Some(Hit::Compact)
    } else if screen.areas.usage_cell.contains(p) {
        Some(Hit::Usage)
    } else {
        None
    }
}

/// 一格和前一格只隔一个空格没有、点了做什么（[`Part`] 的 `tight`、`hit`）。
type Meta = (bool, Option<Hit>);

/// 按钮的样子：强调色；悬停加粗；焦点在上面反色（第 1、2 条）。
fn button_style(screen: &Screen, at: Rect, focused: bool) -> ratatui::style::Style {
    if focused {
        return theme::selected();
    }
    let hovered = screen.pointer.is_some_and(|p| at.contains(p));
    let style = theme::accent();
    if hovered {
        style.add_modifier(ratatui::style::Modifier::BOLD)
    } else {
        style
    }
}

/// 一行怎么分：左边从全的到窄的四种（`lefts`：全的；模型编号只写最后一段的；再把权限级别的字收掉、只留图标的；最后才
/// 收掉供应商名），右边的格子全放得下就用最宽的那种，空出的地方给右边；放不下时先缩模型编号，再由 [`choose`] 从右往左丢
/// 界面块、花费、累计，这些都丢了还放不下才收权限级别的字，再不行收供应商名，上下文留到最后（2026-12-01 主人：「如果窗口过窄，
/// 就按照现在litemiyu的逻辑缩略」；2026-10-11 项目主人：模型编号一长先缩它，空出的地方给右边；2026-10-18：窄了「开放权限」
/// 这些字可以收，图标留着；2026-10-23：供应商名最后再收；2026-12-01：「总消耗应该比供应商更先隐藏」）。
/// 挤的先后：模型编号只写最后一段 → 界面块 → 花费 → 累计 → 权限级别的字 → 供应商名 → 上下文。
/// `button` 是后台按钮连两边的空占几列。交回左边、右边。
fn split(
    lefts: [Vec<Span<'_>>; 4],
    cells: Vec<Part>,
    button: usize,
    width: u16,
) -> (Line<'static>, Line<'static>, Vec<bool>) {
    let need = joined_width(&cells);
    // 界面块、花费、累计（`keep` 不过 [`TOTAL`]）比权限级别的字、供应商名先丢：只留晚丢的那几格（上下文、卡住的红字和
    // 「压缩」）放得下的，照旧写字、写供应商名，丢哪几格由 [`choose`] 在剩下的宽度里挑。
    let need_late = joined_width_of(&above(&cells, TOTAL));
    let fits = |spans: &Vec<Span<'_>>, need: usize| {
        spans.iter().map(Span::width).sum::<usize>() + GAP + button + need <= usize::from(width)
    };
    let [full, short, iconic, bare] = lefts;
    // 收到了权限级别的字、供应商名的（`worded` 是假的），先丢的那几格一格都不再写：收掉字空出来的地方不拿来补回累计。
    let (chosen, worded) = if fits(&full, need) {
        (full, true)
    } else if fits(&short, need_late) {
        (short, true)
    } else if fits(&iconic, need_late) {
        (iconic, false)
    } else {
        (bare, false)
    };
    let left = left_line(chosen, width);
    let room = usize::from(width).saturating_sub(left.width() + GAP + button);
    let mut kept = choose(&cells, room);
    if !worded {
        for (k, part) in kept.iter_mut().zip(&cells) {
            *k &= part.keep > TOTAL;
        }
    }
    let right = Line::from(join(cells, &kept));
    (left, right, kept)
}

/// `keep` 高过 `floor` 的那几格。
fn above(cells: &[Part], floor: u8) -> Vec<&Part> {
    cells.iter().filter(|p| p.keep > floor).collect()
}

/// 这几格照 ` · ` 连起来有几列。
fn joined_width(parts: &[Part]) -> usize {
    joined_width_of(&parts.iter().collect::<Vec<_>>())
}

/// 同 [`joined_width`]，给挑出来的几格。
fn joined_width_of(parts: &[&Part]) -> usize {
    parts
        .iter()
        .enumerate()
        .map(|(i, p)| gap_before(p, i == 0) + p.spans.iter().map(Span::width).sum::<usize>())
        .sum()
}

/// `keep` 不过它的格子（界面块、花费、累计）比权限级别的字、供应商名先丢。
const TOTAL: u8 = usage_cell::KEEP_TOTAL;

/// 按钮从第几列起：左右两段之间的空当（两边各留 `GAP`）正中；放不下是 `None`。
fn middle(left: usize, right: usize, button: usize, width: usize) -> Option<usize> {
    let start = left + GAP;
    let end = width.checked_sub(right + GAP)?;
    let gap = end.checked_sub(start)?;
    (gap >= button).then(|| start + (gap - button) / 2)
}

/// 右边的一格：放不下时先丢 `keep` 小的；`tight` 的和前一格只隔一个空格（用量那一格卡住时的几截）；`hit` 是点了做什么。
#[derive(Clone)]
struct Part {
    keep: u8,
    tight: bool,
    hit: Option<Hit>,
    spans: Vec<Span<'static>>,
}

impl Part {
    fn new(keep: u8, spans: Vec<Span<'static>>) -> Self {
        Self {
            keep,
            tight: false,
            hit: None,
            spans,
        }
    }
}

impl From<usage_cell::Piece> for Part {
    fn from(p: usage_cell::Piece) -> Self {
        Self {
            keep: p.keep,
            tight: p.tight,
            hit: p.hit,
            spans: p.spans,
        }
    }
}

/// 这一格前面隔几列：头一格不隔，`tight` 的一个空格，别的 ` · `。
fn gap_before(part: &Part, first: bool) -> usize {
    match (first, part.tight) {
        (true, _) => 0,
        (false, true) => 1,
        (false, false) => crate::sheet::sep().width(),
    }
}

/// 照 `keep` 从大到小挑，放得进 `room` 列的留下，头一个放不下的连同比它先丢的都不要（从右往左整段收，照 LiteMiyu）；
/// 留下的照原来的先后，用 ` · ` 隔开。
#[cfg(test)]
fn fit(parts: Vec<Part>, room: usize) -> Vec<Span<'static>> {
    let kept = choose(&parts, room);
    join(parts, &kept)
}

/// 照 `keep` 从大到小挑（一样的照原来的先后）：哪几格留下。
fn choose(parts: &[Part], room: usize) -> Vec<bool> {
    let mut order: Vec<usize> = (0..parts.len()).collect();
    // 稳定排序：`keep` 一样的照原来的先后。
    order.sort_by_key(|&i| std::cmp::Reverse(parts[i].keep));
    let mut kept = vec![false; parts.len()];
    for i in order {
        kept[i] = true;
        let chosen: Vec<&Part> = parts
            .iter()
            .zip(&kept)
            .filter(|(_, k)| **k)
            .map(|(p, _)| p)
            .collect();
        // 放不下：这一格和比它先丢的都不画，不拿后面短的补空（2026-12-01 主人：照 LiteMiyu 的收法，那边 2026-11-14 项目主人定的
        // 「宽度不够就从右往左依次省略」；原来 2026-10-11 定的是跳过长的、短的照放）。
        if joined_width_of(&chosen) > room {
            kept[i] = false;
            break;
        }
    }
    kept
}

/// 留下的照原来的先后，用 ` · ` 隔开。
fn join(parts: Vec<Part>, kept: &[bool]) -> Vec<Span<'static>> {
    let parts = parts
        .into_iter()
        .zip(kept)
        .filter(|(_, k)| **k)
        .map(|(p, _)| p);
    let mut spans = Vec::new();
    for (i, part) in parts.enumerate() {
        match gap_before(&part, i == 0) {
            0 => {}
            1 => spans.push(Span::raw(" ")),
            _ => spans.push(Span::styled(crate::sheet::sep(), theme::dim())),
        }
        spans.extend(part.spans);
    }
    spans
}

/// 左边那一段：放不下截掉加 `…`（`tui.md`「框下面那一行」）。
fn left_line(spans: Vec<Span<'_>>, width: u16) -> Line<'static> {
    let owned = spans
        .into_iter()
        .map(|s| Span::styled(s.content.into_owned(), s.style))
        .collect();
    Line::from(super::panel::clip_spans(owned, usize::from(width)))
}

/// 模型那一格写多全（[`split`] 从全的往窄里挑）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Model {
    /// 模型编号接暗色的供应商名。
    Full,
    /// 模型编号只写最后一段（`relaypass/relay-pass/deepseek-v4.1-flash` 写 `deepseek-v4.1-flash`），供应商名照写。
    Short,
    /// 只写最后一段，供应商名也收掉（最窄的时候）。
    Bare,
}

/// 左边那一段：权限级别、模型和端点、思考强度。`model`：模型那一格写多全；`named`：权限级别写字，不写的只留图标。一行放不下
/// 时用窄的（[`split`]）。
fn left<'a>(seen: &Seen<'a>, model: Model, named: bool) -> Vec<Span<'a>> {
    let text = &seen.config.text;
    let t = &seen.talk.transcript;
    match &t.link {
        Link::Connecting => vec![Span::styled(text.connecting.as_str(), theme::dim())],
        Link::Starting => vec![Span::styled(text.core_starting.as_str(), theme::dim())],
        Link::Stopping => vec![Span::styled(text.shutdown.working.as_str(), theme::dim())],
        Link::Reconnecting => vec![Span::styled(text.reconnecting.as_str(), theme::warn())],
        // 整句红字折行写在输入框上面（`above.rs`），这里只写前面那一截。
        Link::Down(reason) | Link::Stopped(reason) => {
            vec![Span::styled(super::above::head(reason), theme::error())]
        }
        Link::Ready => {
            let level = t.level;
            let name = text.levels.get(&level).map_or("", String::as_str);
            let icon = seen.config.layout.level_icons.get(&level);
            let (label, sep) = level_label(icon.map(String::as_str), name, named);
            let level_part = vec![Span::styled(label, theme::level(level))];
            let mut spans = Vec::new();
            // 都在冷却：模型那一格变黄写原因，到点了变回原样（「配置与模型」第 7 条）。
            let now = jiff::Timestamp::now();
            let cooling = t
                .cooling()
                .and_then(|until| cooling_word(until, now, &text.models));
            if let Some(word) = cooling {
                spans.push(Span::styled(word, theme::warn()));
            } else if let Some((shown, endpoint)) = t.shown_model() {
                // 固定的三个池写 `@旗舰池`（`pools.rs`，2026-11-09 项目主人：选了以后底栏不写 `@flagship`）
                let shown = crate::pools::label(&shown, &text.settings.pool_names).unwrap_or(shown);
                spans.extend(model_spans(shown, &endpoint, model));
                // 思考强度（`/effort`）：什么都不发的不写。
                if let Some(effort) = t.effort() {
                    // 强调色（2026-10-02 项目主人：和「工作区」那个蓝一样）。
                    spans.push(Span::styled(crate::sheet::sep(), theme::dim()));
                    spans.push(Span::styled(effort.to_string(), theme::accent()));
                }
            }
            arranged(&seen.config.layout.footer, (level_part, sep), spans)
        }
    }
}

/// 照配置排左段的两件（「挂载位」第 4 条 SL-2）：藏起来的、空的不写；权限级别后面接它自己的分隔（只留图标时是一个空格），
/// 别的之间 ` · `。
fn arranged<'a>(
    config: &[Slot],
    (level, level_sep): (Vec<Span<'a>>, String),
    model: Vec<Span<'a>>,
) -> Vec<Span<'a>> {
    let (order, _) = arrange(&FOOTER_LEFT, config);
    let mut parts = [Some(level), Some(model)];
    let mut out = Vec::new();
    // 前一件是不是权限级别；还没写的是 `None`。
    let mut after_level = None;
    for (name, _) in order {
        let at = usize::from(name == FOOTER_LEFT[1]);
        let Some(part) = parts[at].take().filter(|p| !p.is_empty()) else {
            continue;
        };
        if let Some(level) = after_level {
            let sep = if level {
                level_sep.clone()
            } else {
                crate::sheet::sep()
            };
            out.push(Span::styled(sep, theme::dim()));
        }
        after_level = Some(at == 0);
        out.extend(part);
    }
    out
}

/// 模型那一格：全的写模型编号接暗色的供应商名；窄的先只写编号最后一段、供应商名照写，最窄才收掉供应商名（2026-10-19 项目主人：
/// 宽度不够时供应商信息也可以隐藏；2026-10-23 改：「最后再缩，而不是一开始就缩」，同名的模型分不出是哪家）。
fn model_spans(model: String, endpoint: &str, how: Model) -> Vec<Span<'static>> {
    let name = match how {
        Model::Full => model,
        Model::Short | Model::Bare => model.rsplit('/').next().unwrap_or(&model).to_string(),
    };
    let mut spans = vec![Span::styled(name, theme::model())];
    if how != Model::Bare {
        spans.push(Span::styled(format!(" {endpoint}"), theme::dim()));
    }
    spans
}

/// 权限级别那一格写什么、后面接模型那一格用什么隔开：写字的是「▣ 开放权限」接 ` · `；窄了只留图标的是「▣」接一个空格，
/// 不留 ` · `（2026-10-19 项目主人：字收掉了，那个点也收掉）。没有图标的照旧写字。
fn level_label(icon: Option<&str>, name: &str, named: bool) -> (String, String) {
    match icon {
        Some(icon) if !named => (icon.trim_end().to_string(), " ".to_string()),
        _ => (format!("{}{name}", icon.unwrap_or("")), crate::sheet::sep()),
    }
}

/// 都在冷却时模型那一格写什么：知道几时恢复的写还要几分钟（向上取整），不知道的只写都在冷却；到点了是 `None`。
fn cooling_word(
    until: Option<jiff::Timestamp>,
    now: jiff::Timestamp,
    texts: &crate::config::ModelTexts,
) -> Option<String> {
    let Some(until) = until else {
        return Some(texts.cooling.clone());
    };
    let left = until.duration_since(now).as_secs();
    if left <= 0 {
        return None;
    }
    let minutes = (left + 59) / 60;
    Some(texts.cooling_until.replace("{n}", &minutes.to_string()))
}

mod right;
#[cfg(test)]
mod tests;
