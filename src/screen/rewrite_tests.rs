//! 整行重写（[`super::Screen::rewrite_rows`]）：终端自己把一行画坏了（macOS「终端」把输入法预编辑插进光标那一行，
//! 后面的字被挤出窗口，收回来时那几格空着），界面比出来没变，只写变了的格子补不回来；标了要整行重写的下一帧补回来。

use super::rig::Rig;

const W: u16 = 40;
const H: u16 = 6;

/// 画坏第 `y` 行（从 0 数）第 `x` 格往后：像「终端」收回预编辑以后，挤出窗口的那几格成了空的。
fn squeeze(rig: &mut Rig, y: u16, x: u16) {
    let bytes = format!("\x1b[{};{}H\x1b[K", y + 1, x + 1);
    rig.model.process(bytes.as_bytes());
}

/// 输入框那几行：上下边框，中间一行字，右边是边框。
fn input_box(text: &str) -> [(u16, String); 3] {
    let inner = usize::from(W) - 2;
    [
        (2, format!("╭{}╮", "─".repeat(inner))),
        (3, format!("│{text:<inner$}│")),
        (4, format!("╰{}╯", "─".repeat(inner))),
    ]
}

fn lines(rows: &[(u16, String)]) -> Vec<(u16, &str)> {
    rows.iter().map(|(y, s)| (*y, s.as_str())).collect()
}

#[test]
fn a_squeezed_row_stays_broken_unless_it_is_rewritten() {
    // 不标：这一帧只写变了的那一格，被挤掉的右半边（连右边框）还空着。这一条说明为什么要整行重写。
    let mut rig = Rig::new(W, H);
    rig.lines(&lines(&input_box("ab")), None);
    squeeze(&mut rig, 3, 3);
    rig.lines(&lines(&input_box("abc")), None);
    assert!(
        !rig.shown(3).ends_with('│'),
        "不标的补不回来：「{}」",
        rig.shown(3)
    );
}

#[test]
fn a_row_marked_for_rewrite_is_written_whole_on_the_next_frame() {
    let mut rig = Rig::new(W, H);
    rig.lines(&lines(&input_box("ab")), None);
    squeeze(&mut rig, 3, 3);
    rig.screen.rewrite_rows([3]);
    let (buf, _) = rig.lines(&lines(&input_box("abc")), None);
    rig.matches(&buf);
    // 只管下一帧：再画同样的一帧，一格都不写。
    squeeze(&mut rig, 3, 10);
    let (_, bytes) = rig.lines(&lines(&input_box("abc")), None);
    assert!(
        !rig.shown(3).ends_with('│') && super::rig::moves(&bytes).is_empty(),
        "画完就忘：{bytes:?}"
    );
}

#[test]
fn a_row_marked_for_rewrite_is_written_whole_when_waking_up() {
    // 闲下来放掉了缓冲，醒来的那一帧照指纹分段写：标了的那一行每一段都写。
    let mut rig = Rig::new(W, H);
    rig.lines(&lines(&input_box("ab")), None);
    rig.screen.park();
    squeeze(&mut rig, 3, 3);
    rig.screen.rewrite_rows([3, 99]);
    let (buf, _) = rig.lines(&lines(&input_box("abc")), None);
    rig.matches(&buf);
}

#[test]
fn rows_off_the_screen_are_ignored() {
    let mut rig = Rig::new(W, H);
    rig.lines(&lines(&input_box("ab")), None);
    rig.screen.rewrite_rows([H, H + 5]);
    let (buf, bytes) = rig.lines(&lines(&input_box("ab")), None);
    assert!(super::rig::moves(&bytes).is_empty(), "{bytes:?}");
    rig.matches(&buf);
}
