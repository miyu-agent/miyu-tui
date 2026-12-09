//! 空会话的首页（蓝图 `tui.md`「空会话的首页」）：吉祥物 · 空一行 · 输入框 · 框下面那一行，整组上下居中；
//! 放不下不画吉祥物。

use std::time::Instant;

use ratatui::Frame;
use ratatui::layout::Rect;

use super::Areas;
use crate::app::{MascotState, Screen, Seen};
use crate::config::Layout;

/// 首页输入框里放字的宽度：框收窄到 `home_max_width`（「空会话的首页」第 2 条）。输入框上面那一块照它排，和框里的字一样宽。
pub fn text_width(area_width: u16, layout: &Layout) -> u16 {
    let width = super::box_width(area_width, layout).min(layout.home_max_width);
    let m = super::margins::margins(layout, area_width);
    width.saturating_sub(2 + m.pad_left + m.pad_right).max(1)
}

/// 首页各块的位置。`mascot` 是吉祥物占几列几行，`menu_rows` 是列表要露出几行（贴在输入框上面，盖住上面的东西，
/// 输入框不挪）；`widget_rows` 是界面块要几行（工作目录、子代理状态行下面，空一行接着画，蓝图「界面块」第 2 条）。
#[allow(clippy::too_many_arguments)]
pub fn areas(
    area: Rect,
    rows: &dyn Fn(u16) -> u16,
    layout: &Layout,
    mascot: (u16, u16),
    menu_rows: u16,
    agent_rows: u16,
    above_rows: u16,
    widget_rows: u16,
) -> Areas {
    // 首页的输入框收窄，和吉祥物成一组（「空会话的首页」第 2 条）。
    let width = super::box_width(area.width, layout).min(layout.home_max_width);
    let x = area.x + (area.width - width) / 2;
    let m = super::margins::margins(layout, area.width);
    let text_width = text_width(area.width, layout);
    let rows = rows(text_width);
    // 输入框（上下两条边和字）和框下面那一行一直在；输入框上面那一块（`above.rs`）、吉祥物各连下面的空行。
    let above_h = if above_rows > 0 { above_rows + 1 } else { 0 };
    // 框下面那一行下面：空一行、工作目录（第 2 条）。
    let base = rows + 2 + 1 + 2 + agent_rows + above_h;
    let (cols, tall) = mascot;
    let mascot_h = tall + 1;
    let show_mascot = cols <= area.width && base + mascot_h <= area.height;
    // 界面块最先让（「界面块」第 1 条）：吉祥物放得下就照放，块只用剩下的；连标题带一行都放不下的不画。
    let spare = area
        .height
        .saturating_sub(base + if show_mascot { mascot_h } else { 0 });
    let widget_h = if widget_rows > 0 {
        (widget_rows + 1).min(spare)
    } else {
        0
    };
    let widget_h = if widget_h >= 3 { widget_h } else { 0 };
    let total = base + widget_h + if show_mascot { mascot_h } else { 0 };
    let mut y = area.y + area.height.saturating_sub(total) / 2;
    // 开着列表、输入框上面放不下：整组往下挪，挪到底为止（「窗口小的时候」第 1 条）。
    let over = if show_mascot { mascot_h } else { 0 };
    let lowest = area.bottom().saturating_sub(total);
    y = y.max((area.y + menu_rows.saturating_sub(over)).min(lowest));
    let mascot = if show_mascot {
        let at = Rect::new(area.x + (area.width - cols) / 2, y, cols, tall);
        y += mascot_h;
        at
    } else {
        Rect::new(area.x, y, 0, 0)
    };
    let frame = Rect::new(x, y + above_h, width, rows + 2).intersection(area);
    let inner_x = frame.x + 1 + m.pad_left;
    let text = Rect::new(inner_x, frame.y + 1, text_width, rows).intersection(frame);
    let footer = Rect::new(inner_x, frame.bottom(), text_width, 1).intersection(area);
    let cwd = Rect::new(inner_x, footer.bottom() + 1, text_width, 1).intersection(area);
    // 列表只用输入框上面剩下的行（「窗口小的时候」第 1 条）。
    let (menu_y, menu_rows) = super::above(frame.y, area.y, menu_rows);
    let menu = Rect::new(frame.x, menu_y, frame.width, menu_rows);
    // 输入框上面那一块在列表（没开时是输入框）上面，下面空一行。
    let (above_y, above_rows) = super::above(menu_y.saturating_sub(1), area.y, above_rows);
    let above_y = if above_rows > 0 { above_y } else { menu_y };
    let above_block = Rect::new(inner_x, above_y, text_width, above_rows);
    // 没有正文：高是 0，底边在输入框（开着列表时是列表）上面一行，提示照它浮着（「提示」）。
    let body = Rect::new(frame.x, above_y.saturating_sub(1), frame.width, 0);
    let agents = super::agents_area(inner_x, text_width, cwd.bottom(), agent_rows, layout)
        .intersection(area);
    let below = cwd.bottom().max(agents.bottom()) + 1;
    let widgets =
        Rect::new(inner_x, below, text_width, widget_h.saturating_sub(1)).intersection(area);
    Areas {
        body,
        menu,
        menu_text: super::list_text(menu, inner_x, text_width, layout),
        frame,
        text,
        footer,
        mascot,
        cwd,
        agents,
        above_block,
        widgets,
        ..Areas::default()
    }
}

/// 画吉祥物；顺手定吉祥物往哪看（`tui.md`「空会话的首页」第 6、7 条）：输入框里有字看输入光标，
/// 没字看鼠标指针，都没有看正前方。输入框、框下面那一行照平常画，要先画好输入框（光标的位置照它）。
pub fn draw(
    frame: &mut Frame,
    areas: Areas,
    seen: &Seen,
    screen: &Screen,
    mascot: &mut MascotState,
) {
    // 工作目录：暗，放不下从前面截掉（第 2 条）。人格、预设不写（2026-10-08 项目主人：不用显示，侧边栏有）。
    let cwd = super::panel::tail(seen.current_workspace(), usize::from(areas.cwd.width));
    let line = ratatui::text::Line::from(ratatui::text::Span::styled(cwd, crate::theme::dim()));
    frame.render_widget(ratatui::widgets::Paragraph::new(line), areas.cwd);
    if areas.mascot.height == 0 {
        return;
    }
    let look = &seen.config.mascot;
    // 开着列表：被顶到列表上面（中间空一行），关了停一会儿再走回来（第 4 条）。
    // 开着列表时输入框上面那一块也被顶到列表上面，吉祥物再被它顶上去。
    let top = if areas.above_block.height > 0 {
        areas.above_block.y
    } else {
        areas.menu.y
    };
    // 抽屉把输入框撑高时也一样顶上去（「确认和提问的抽屉」第 2 条）。
    let pushed = areas.menu.height > 0 || seen.talk.drawers.open();
    let needed = pushed.then(|| i32::from(top) - 1 - i32::from(areas.mascot.height));
    let now = Instant::now();
    let placed = mascot.perch.place(areas.mascot.y, needed, now, &look.perch);
    // 被顶上去张一下嘴、走下来一路张着（第 9 条）。
    if mascot.perch.take_hop() {
        mascot.mouth.hop(now, &look.mouth);
    }
    let walking = mascot.perch.walking(now, &look.perch);
    mascot.mouth.hold(walking.then_some(look.mouth.walk));
    let Some(y) = placed else {
        return;
    };
    let areas = Areas {
        mascot: Rect { y, ..areas.mascot },
        ..areas
    };
    super::avatar_view::draw(
        frame,
        areas.mascot,
        (seen, screen, &mut *mascot),
        crate::app::Place::Home,
        false,
    );
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use ratatui::layout::Rect;

    use super::areas;
    use crate::config::Config;
    use crate::input::InputBox;

    fn input() -> InputBox {
        InputBox::new(8, Duration::from_millis(400))
    }

    #[test]
    fn the_whole_group_is_centred_vertically() {
        let layout = Config::builtin().unwrap().layout;
        let a = areas(
            Rect::new(0, 0, 100, 40),
            &|w| input().rows(w),
            &layout,
            (36, 16),
            0,
            0,
            0,
            0,
        );
        // 吉祥物 16 · 空 · 输入框 3 · 框下面 1 · 空 · 工作目录：共 23 行，上面空 (40 − 23) ÷ 2 = 8 行，多出来的一行放下面。
        assert_eq!((a.mascot.y, a.mascot.height, a.mascot.width), (8, 16, 36));
        assert_eq!(a.mascot.x, (100 - 36) / 2, "吉祥物左右居中");
        assert_eq!(a.frame.y, a.mascot.bottom() + 1, "中间只空一行，不写字");
        assert_eq!(a.frame.height, 3);
        assert_eq!(a.footer.y, a.frame.bottom());
        assert_eq!(a.cwd.y, a.footer.bottom() + 1, "框下面那一行下面空一行");
        assert_eq!((a.cwd.x, a.cwd.height), (a.footer.x, 1), "和框里的字左对齐");
        assert_eq!(40 - a.cwd.bottom(), 9);
    }

    #[test]
    fn the_home_box_is_at_most_home_max_width() {
        let layout = Config::builtin().unwrap().layout;
        let a = areas(
            Rect::new(0, 0, 200, 40),
            &|w| input().rows(w),
            &layout,
            (36, 16),
            0,
            0,
            0,
            0,
        );
        assert_eq!(a.frame.width, layout.home_max_width, "宽窗口里收窄");
        assert_eq!(a.frame.x, (200 - layout.home_max_width) / 2, "左右居中");
        let b = areas(
            Rect::new(0, 0, 60, 40),
            &|w| input().rows(w),
            &layout,
            (36, 16),
            0,
            0,
            0,
            0,
        );
        assert!(b.frame.width < layout.home_max_width, "窄窗口照平常的宽度");
    }

    #[test]
    fn the_agent_rows_sit_under_the_footer_and_count_in_the_group() {
        let layout = Config::builtin().unwrap().layout;
        let a = areas(
            Rect::new(0, 0, 100, 40),
            &|w| input().rows(w),
            &layout,
            (36, 15),
            0,
            4,
            0,
            0,
        );
        assert_eq!(
            (a.agents.y, a.agents.height),
            (a.cwd.bottom(), 4),
            "接在工作目录后面"
        );
        // 每行前面那两格在提示符那一列，● ○ 和框下面那一行的 ▣ 同一列（2026-09-30 项目主人）。
        assert_eq!(a.agents.x + 2, a.footer.x, "圆圈和框下面那一行的字左对齐");
        // 吉祥物 15 · 空 · 输入框 3 · 框下面 1 · 空 · 工作目录 · 子代理 4：共 26 行。
        assert_eq!(a.mascot.y, (40 - 26) / 2);
    }

    #[test]
    fn the_home_above_block_is_laid_out_as_wide_as_the_home_box() {
        // 首页的输入框收窄了，输入框上面那一块照首页框里的字宽排，不照正文的宽度（照正文排的长句会被框的宽度裁掉）。
        let layout = Config::builtin().unwrap().layout;
        let area = Rect::new(0, 0, 140, 40);
        let a = areas(area, &|w| input().rows(w), &layout, (36, 15), 0, 0, 6, 0);
        assert_eq!(a.above_block.width, super::text_width(area.width, &layout));
        assert!(
            super::text_width(area.width, &layout) < super::super::text_width(area.width, &layout),
            "宽窗口下首页比正文窄"
        );
    }

    #[test]
    fn the_above_block_sits_between_the_mascot_and_the_box() {
        let layout = Config::builtin().unwrap().layout;
        let a = areas(
            Rect::new(0, 0, 100, 40),
            &|w| input().rows(w),
            &layout,
            (36, 15),
            0,
            0,
            6,
            0,
        );
        // 吉祥物 15 · 空 · 那一块 6 · 空 · 输入框 3 · 框下面 1 · 空 · 工作目录：共 29 行。
        assert_eq!(a.mascot.y, (40 - 29) / 2);
        assert_eq!(a.above_block.y, a.mascot.bottom() + 1);
        assert_eq!(
            (a.above_block.height, a.above_block.bottom() + 1),
            (6, a.frame.y)
        );
        assert_eq!(a.above_block.x, a.text.x, "和框里的字左对齐");
        // 开着列表：那一块在列表上面，输入框不挪。
        let b = areas(
            Rect::new(0, 0, 100, 40),
            &|w| input().rows(w),
            &layout,
            (36, 15),
            4,
            0,
            6,
            0,
        );
        assert_eq!(b.frame, a.frame);
        assert_eq!(b.above_block.bottom() + 1, b.menu.y);
    }

    #[test]
    fn a_long_directory_is_cut_from_the_front() {
        assert_eq!(
            crate::ui::panel::tail("~/Documents/github/miyu", 10),
            "…thub/miyu"
        );
        assert_eq!(crate::ui::panel::tail("~/src", 10), "~/src");
    }

    #[test]
    fn a_short_window_drops_the_mascot() {
        let layout = Config::builtin().unwrap().layout;
        let a = areas(
            Rect::new(0, 0, 100, 12),
            &|w| input().rows(w),
            &layout,
            (36, 16),
            0,
            0,
            0,
            0,
        );
        assert_eq!(a.mascot.height, 0, "放不下吉祥物");
        assert_eq!(
            a.frame.y, 3,
            "输入框 3 · 框下面 1 · 空 · 工作目录：共 6 行，照样居中"
        );
        assert_eq!(a.footer.y, 6);
        assert_eq!(a.cwd.y, 8);
    }

    #[test]
    fn widgets_give_way_before_the_mascot() {
        let layout = Config::builtin().unwrap().layout;
        let place = |height: u16| {
            areas(
                Rect::new(0, 0, 100, height),
                &|w| input().rows(w),
                &layout,
                (36, 15),
                0,
                0,
                0,
                6,
            )
        };
        // 整组 6 行、吉祥物连空行 16 行：高 29 都放得下，块在工作目录下面空一行。
        let roomy = place(29);
        assert_eq!(roomy.mascot.height, 15);
        assert_eq!(roomy.widgets.y, roomy.cwd.y + 2);
        assert_eq!(roomy.widgets.height, 6);
        // 矮一点：吉祥物照放，块只用剩下的（「界面块」第 1 条）。
        let tight = place(26);
        assert_eq!(tight.mascot.height, 15);
        assert_eq!(tight.widgets.height, 3);
        // 剩下的连空行、标题、一行内容都放不下（剩两行）：块不画，吉祥物照放。
        let none = place(24);
        assert_eq!(none.mascot.height, 15);
        assert_eq!(none.widgets.height, 0);
        // 吉祥物也放不下：不画吉祥物，块照放。
        let short = place(20);
        assert_eq!(short.mascot.height, 0);
        assert_eq!(short.widgets.height, 6);
    }

    #[test]
    fn a_list_leaves_the_box_alone_and_the_mascot_where_it_would_be() {
        let layout = Config::builtin().unwrap().layout;
        let closed = areas(
            Rect::new(0, 0, 100, 40),
            &|w| input().rows(w),
            &layout,
            (36, 15),
            0,
            0,
            0,
            0,
        );
        let open = areas(
            Rect::new(0, 0, 100, 40),
            &|w| input().rows(w),
            &layout,
            (36, 15),
            5,
            0,
            0,
            0,
        );
        assert_eq!(open.frame, closed.frame, "输入框不挪");
        assert_eq!((open.menu.y, open.menu.height), (closed.frame.y - 5, 5));
        // 吉祥物在哪由 `mascot::Perch` 定（顶上去、停住、走下来），这里给的是不开列表时的位置。
        assert_eq!(open.mascot, closed.mascot);
    }
}
