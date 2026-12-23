//! 悬浮窗（蓝图「配置页」第 14、15、20 条）：浅一档的底、不画边框；标题、一行一项，选中的那一行左边强调色竖条、底色深一档；
//! 报错、按钮、按键提示。配置页的几种窗都照它画；引导「主题」那一步的选择窗也是它（2026-10-14 项目主人：和配置页选值的
//! 列表同一个组件、同一套键）。点到哪一行交回什么，各页自己定（`H`）。

use ratatui::Frame;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use unicode_width::UnicodeWidthStr;

use crate::caret::Caret;
use crate::settings::pages::choose::Choose;
use crate::theme;

mod slide;
#[cfg(test)]
mod tests;

/// 窗里的一行行，画之前先排好。
pub struct Lines<H> {
    pub title: Option<(String, String)>,
    pub body: Vec<Body<H>>,
    pub error: Option<String>,
    pub buttons: Vec<(String, bool)>,
    /// 按钮的快捷键，暗着写在按钮名字后面（发版前 check 第 30 条：长列表不用挪到按钮上也知道怎么存）；没有的不写。
    pub keys: Vec<String>,
    pub button: Option<usize>,
    pub hints: Vec<[String; 2]>,
    /// 正在改的那一行：第几行、光标在第几列。
    pub caret: Option<(usize, u16)>,
    /// 光标那一行是单行输入框的：框里的字从第几列起。字比窗宽时只露光标附近那一截，碰到左右边才挪（`floating/slide.rs`，
    /// 审计 #084）；`None` 的整行照画。
    pub field: Option<u16>,
    /// 输入框露的那一截从字的第几列起：画之前填上一帧的，画完是这一帧的（同 `top`）。
    pub left: usize,
    /// 光标在第几行、只照它滚不铺整行（功能树两列，光标那一格自己画，`ui/feature_tree.rs`）；`None` 的照 `focused` 那一行。
    pub focus: Option<usize>,
    /// 窗里从第几行露起：画之前填上一帧的，画完是这一帧的（叫的人记着，下一帧再交回来）。选中的碰到上下边才挪（`menu::edge`，
    /// 2026-10-27 项目主人：往下滚到底以后往回一下就整页往上翻，要碰到上边才翻）。
    pub top: usize,
    /// 前几行钉在窗顶不滚（池的窗到搜索框为止，2026-11-14 主人）；`top` 只管后面那一段。0 是整个一起滚。
    pub fixed: usize,
}

impl<H> Default for Lines<H> {
    fn default() -> Self {
        Self {
            title: None,
            body: Vec::new(),
            error: None,
            buttons: Vec::new(),
            keys: Vec::new(),
            button: None,
            hints: Vec::new(),
            caret: None,
            field: None,
            left: 0,
            focus: None,
            top: 0,
            fixed: 0,
        }
    }
}

/// 一行：字、选中没有、点到它是什么。
pub struct Body<H> {
    pub line: Line<'static>,
    pub focused: bool,
    pub hit: Option<H>,
}

impl<H> Lines<H> {
    pub fn title(&mut self, title: String, sub: String) {
        self.title = Some((title, sub));
    }

    pub fn plain(&mut self, line: Line<'static>) {
        self.body.push(Body {
            line,
            focused: false,
            hit: None,
        });
    }

    /// 窗有多高：一行一项，加上标题、按钮、按键提示和中间的空行，报错折几行就多几行；最高 `max`。
    pub fn height(&self, width: u16, max: u16) -> u16 {
        let errors = self.error.as_deref().map_or(0, |e| {
            error_rows(e, usize::from(width.saturating_sub(4))).len()
        });
        (self.body.len() as u16 + 8 + errors as u16).min(max)
    }
}

/// 选择窗的一行行：一个选项一行，选不了的暗着、后面黄字写原因，核心的暗字（`note`）接在后面；说明（`description`）暗色写在
/// 名字下面、折行写全，和名字算同一项（「配置页」第 33 条「选项的说明和提示」）。点到第几行交回 `row(i)`。
pub fn choose<H>(
    lines: &mut Lines<H>,
    choose: &Choose,
    hints: Vec<[String; 2]>,
    width: u16,
    row: impl Fn(usize) -> H,
) {
    lines.title(choose.title.clone(), String::new());
    let room = usize::from(width.saturating_sub(6));
    for (i, c) in choose.choices.iter().enumerate() {
        let style = if c.off.is_some() {
            theme::dim()
        } else {
            Style::new()
        };
        let mut spans = vec![Span::raw("  ")];
        // 主色的候选：前面一块那个颜色。
        if let Some(rgb) = choose
            .swatches
            .then(|| c.value.as_str().and_then(crate::theme::persona::hex))
            .flatten()
        {
            spans.push(swatch(rgb));
            spans.push(Span::raw(" "));
        }
        spans.push(Span::styled(fit(&c.label, room), style));
        let used = c.label.width() + 2;
        if let Some(off) = &c.off {
            spans.push(Span::styled(
                fit(&format!("  {off}"), room.saturating_sub(used)),
                theme::warn(),
            ));
        } else if let Some(note) = &c.note {
            spans.push(Span::styled(
                fit(&format!("  {note}"), room.saturating_sub(used)),
                theme::dim(),
            ));
        }
        lines.body.push(Body {
            line: Line::from(spans),
            focused: i == choose.sel,
            hit: Some(row(i)),
        });
        let said = c.description.as_deref().filter(|d| !d.trim().is_empty());
        for text in said.map_or_else(Vec::new, |d| {
            crate::cells::wrap(d, room.saturating_sub(2).max(1))
        }) {
            lines.body.push(Body {
                line: Line::from(vec![Span::raw("  "), Span::styled(text, theme::dim())]),
                focused: i == choose.sel,
                hit: Some(row(i)),
            });
        }
    }
    lines.hints = hints;
}

/// 一块颜色（两格宽）：主色的候选、外观页「主色」那一项的值。
pub fn swatch(rgb: u32) -> Span<'static> {
    let [_, r, g, b] = rgb.to_be_bytes();
    let swatch = crate::sheet::mark(|m| &m.swatch);
    Span::styled(swatch, Style::new().fg(ratatui::style::Color::Rgb(r, g, b)))
}

/// 在 `area` 正中画一个 `width` 宽的窗：点得到的行、按钮记进 `hits`，按钮交回 `button(i)`。
pub fn centered<H: Copy>(
    frame: &mut Frame,
    area: Rect,
    (width, max_height): (u16, u16),
    lines: &mut Lines<H>,
    (hits, button): (&mut Vec<(Rect, H)>, impl Fn(usize) -> H),
    caret: &mut Caret,
) {
    let height = lines.height(width, max_height);
    let rect = Rect::new(
        area.x + (area.width.saturating_sub(width)) / 2,
        area.y + (area.height.saturating_sub(height)) / 2,
        width,
        height,
    );
    paint(frame, rect, lines, (hits, button), caret);
}

/// 铺底色、写标题、滚着写一行行、出错的一句、按钮、按键提示。
fn paint<H: Copy>(
    frame: &mut Frame,
    rect: Rect,
    lines: &mut Lines<H>,
    (hits, button): (&mut Vec<(Rect, H)>, impl Fn(usize) -> H),
    caret: &mut Caret,
) {
    // 先把格子整个清掉（字色、修饰都不留，不然窗里的字带着后面那页的暗色），再铺底色。
    let buf = frame.buffer_mut();
    crate::ui::wide::cover(buf, rect);
    buf.set_style(rect, theme::panel());
    let inner = Rect::new(
        rect.x + 2,
        rect.y + 1,
        rect.width.saturating_sub(4),
        rect.height.saturating_sub(2),
    );
    // 标题写在窗里第一行：窗矮到只剩上下边（1 行高的窗口里）时那一行在窗外、可能在缓冲区外，不写（审计 2026-11-28 第 9 条）。
    if let Some((title, sub)) = lines.title.as_ref().filter(|_| inner.height > 0) {
        buf.set_string(
            inner.x,
            inner.y,
            fit(title, inner.width as usize),
            theme::accent().add_modifier(Modifier::BOLD),
        );
        let w = sub.width() as u16;
        if !sub.is_empty() && w + title.width() as u16 + 2 < inner.width {
            buf.set_string(inner.right() - w, inner.y, sub, theme::dim());
        }
    }
    let errors = lines
        .error
        .as_deref()
        .map(|e| error_rows(e, usize::from(inner.width)))
        .unwrap_or_default();
    let room = inner.height.saturating_sub(6 + errors.len() as u16) as usize;
    let focus = lines
        .focus
        .or_else(|| lines.body.iter().position(|b| b.focused))
        .unwrap_or(0);
    // 钉在顶上的几行（`fixed`）：后面那一段至少露三行，窗太矮时钉住的先让出来、跟着滚
    let fixed = lines
        .fixed
        .min(lines.body.len())
        .min(room.saturating_sub(3));
    let scroll = room - fixed;
    let rest = lines.body.len() - fixed;
    let top = if focus >= fixed {
        crate::menu::edge(focus - fixed, None, lines.top, rest, scroll)
    } else {
        lines.top.min(rest.saturating_sub(scroll))
    };
    let top = if fixed == 0 && lines.caret.is_some_and(|(row, _)| row == 0) {
        0
    } else {
        top
    };
    lines.top = top;
    let shown = (0..fixed).chain(fixed + top..(fixed + top + scroll).min(lines.body.len()));
    for (offset, at) in shown.enumerate() {
        let body = &lines.body[at];
        let y = inner.y + 2 + offset as u16;
        let row = Rect::new(inner.x, y, inner.width, 1);
        if body.focused {
            frame.buffer_mut().set_style(row, theme::row_focus());
            bar(frame, row);
        }
        // 正在改的单行输入框：字比窗宽的只露光标附近那一截（「配置页」第 15 条）。
        let typing = lines.caret.filter(|&(caret_at, _)| caret_at == at);
        let (line, caret_x) = match (typing, lines.field) {
            (Some((_, x)), Some(from)) => {
                let (line, x, left) = slide::slide(&body.line, (from, x), row.width, lines.left);
                lines.left = left;
                (std::borrow::Cow::Owned(line), Some(x))
            }
            (typing, _) => (
                std::borrow::Cow::Borrowed(&body.line),
                typing.map(|(_, x)| x),
            ),
        };
        frame.buffer_mut().set_line(row.x, y, &line, row.width);
        // 没有颜色可靠的（[`theme::arrows`]）只靠行首的箭头看出选中：每一行行首空两格，箭头在字后面再写一遍，不让那两格空白
        // 盖掉（check 13 ②，2026-11-14 主人验收：tty 里上下挪看不出动）。有颜色的照旧靠底色。
        // 一项占几行的（选项的说明）只在第一行写箭头。
        let lead = !(at > 0 && lines.body[at - 1].focused);
        if body.focused && theme::arrows() && lead {
            bar(frame, row);
        }
        if let Some(hit) = body.hit {
            hits.push((row, hit));
        }
        if let Some(x) = caret_x {
            caret.put(
                Position::new((row.x + x).min(row.right().saturating_sub(1)), y),
                true,
            );
        }
    }
    let mut y = inner.bottom().saturating_sub(3);
    // 报错、按钮、按键提示：落在窗里的才画。终端只有四五行高时它们算到窗外，原来 `y - 1` 下溢崩溃（review A7）。
    let inside = |y: u16| y >= inner.y && y < inner.bottom();
    // 报错折行写全（最多三行），写在按钮上面（2026-10-13 验收 T-181：原来一行截掉，「最长 64 个字符」看不到）。
    for (i, text) in errors.iter().rev().enumerate() {
        if let Some(above) = y.checked_sub(1 + i as u16).filter(|&r| inside(r)) {
            frame
                .buffer_mut()
                .set_string(inner.x, above, text, theme::error());
        }
    }
    if inside(y) {
        let at = Position::new(inner.x, y);
        for (i, rect) in keyed_row(frame, at, (&lines.buttons, &lines.keys), lines.button)
            .into_iter()
            .enumerate()
        {
            hits.push((rect, button(i)));
        }
    }
    // 按钮和按键提示之间空一行（2026-10-07 项目主人）。
    y += 2;
    if inside(y) {
        frame.buffer_mut().set_line(
            inner.x,
            y,
            &hint_line_within(&lines.hints, usize::from(inner.width)),
            inner.width,
        );
    }
}

/// 一排按钮从 `at` 往右画：`[ 名字 ]`，隔两列；停着的铺选中色，危险的停着时反白红色。交回每个按钮占的地方（点按钮用）。
pub fn button_row(
    frame: &mut Frame,
    at: Position,
    buttons: &[(String, bool)],
    selected: Option<usize>,
) -> Vec<Rect> {
    keyed_row(frame, at, (buttons, &[]), selected)
}

/// 同 [`button_row`]，第几个按钮在 `keys` 里有快捷键的，名字后面空一格暗着写它：`[ 保存 s ]`；停着的整个照选中色。
fn keyed_row(
    frame: &mut Frame,
    at: Position,
    (buttons, keys): (&[(String, bool)], &[String]),
    selected: Option<usize>,
) -> Vec<Rect> {
    let mut x = at.x;
    let mut rects = Vec::new();
    for (i, (label, danger)) in buttons.iter().enumerate() {
        let style = match (selected == Some(i), danger) {
            (true, true) => theme::error().add_modifier(Modifier::REVERSED),
            (true, false) => theme::picked_button(),
            _ => Style::new(),
        };
        let key = keys.get(i).filter(|k| !k.is_empty());
        let key_style = if selected == Some(i) {
            style
        } else {
            theme::dim()
        };
        let mut spans = vec![Span::styled(format!("[ {label}"), style)];
        if let Some(key) = key {
            spans.push(Span::styled(" ", style));
            spans.push(Span::styled(key.clone(), key_style));
        }
        spans.push(Span::styled(" ]", style));
        let line = Line::from(spans);
        let w = line.width() as u16;
        frame.buffer_mut().set_line(x, at.y, &line, w);
        rects.push(Rect::new(x, at.y, w, 1));
        x += w + 2;
    }
    rects
}

/// 报错折成几行：最多三行，还放不下的第三行截掉加「…」。
fn error_rows(error: &str, width: usize) -> Vec<String> {
    let mut rows = crate::cells::wrap(error, width.max(1));
    if rows.len() > 3 {
        let rest: String = rows.split_off(2).concat();
        rows.push(fit(&rest, width));
    }
    rows
}

/// 一行按键提示：整行暗下去，键暗色、说明更暗，每格隔三列（「配置页」第 42 条，2026-10-09 项目主人：「底下这种按键提示
/// 我觉得才应该是暗色」；原来键是黄的，比内容还亮）。放不进 `width` 列时先把几条之间的空收窄（三格、两格、一格），每条都留全
/// （发版前 check 57：「软件包」页多了 `r 刷新`，80 列的窗口里最后一条被右边的「第几个/一共几个」压成半截）；一格还放不下的
/// 从后往前整条去掉，不在半截截断。
pub fn hint_line_within(hints: &[[String; 2]], width: usize) -> Line<'_> {
    (1..=hints.len())
        .rev()
        .find_map(|n| {
            (1..=3)
                .rev()
                .map(|gap| gapped(&hints[..n], gap))
                .find(|line| line.width() <= width)
        })
        .unwrap_or_default()
}

/// 同 [`hint_line_within`]，最后一条（`Esc 返回`）留到最后：放不下时从它前面那一条往前去掉（「文件修改」第 2 条，按键多了
/// 两个，照原来的去法窄窗口里先没了的是怎么出去）。
pub fn hint_line_keeping_last(hints: &[[String; 2]], width: usize) -> Line<'_> {
    let Some((last, rest)) = hints.split_last() else {
        return Line::default();
    };
    (0..=rest.len())
        .rev()
        .find_map(|n| {
            (1..=3)
                .rev()
                .map(|gap| gapped(rest[..n].iter().chain([last]), gap))
                .find(|line| line.width() <= width)
        })
        .unwrap_or_default()
}

fn gapped<'a>(hints: impl IntoIterator<Item = &'a [String; 2]>, gap: usize) -> Line<'a> {
    let mut spans = Vec::new();
    for (i, [key, what]) in hints.into_iter().enumerate() {
        if i > 0 {
            spans.push(Span::raw(" ".repeat(gap)));
        }
        spans.push(Span::styled(key.as_str(), theme::dim()));
        spans.push(Span::styled(format!(" {what}"), theme::faint()));
    }
    Line::from(spans)
}

/// 选中的那一行左边的竖条：强调色，不铺底的主题换选中色（`theme::picked_mark`）。没有颜色可靠的（[`theme::arrows`]）
/// 换成箭头（主题的 `marks.pointer`，同列表选中的那一个），只写第一行：行首两格。
pub fn bar(frame: &mut Frame, row: Rect) {
    if theme::arrows() {
        let pointer = crate::sheet::mark(|m| &m.pointer);
        frame
            .buffer_mut()
            .set_string(row.x, row.y, pointer, theme::picked());
        return;
    }
    for y in row.y..row.bottom() {
        frame.buffer_mut().set_string(
            row.x,
            y,
            crate::sheet::mark(|m| &m.bar),
            theme::picked_mark(),
        );
    }
}

/// 字太长裁掉、末尾写「…」。
pub fn fit(text: &str, width: usize) -> String {
    if text.width() <= width {
        return text.to_string();
    }
    let mark = crate::sheet::ellipsis();
    let mut out = String::new();
    for c in text.chars() {
        let w = unicode_width::UnicodeWidthChar::width(c).unwrap_or(0);
        if out.width() + w + mark.width() > width {
            break;
        }
        out.push(c);
    }
    out.push_str(&mark);
    out
}
