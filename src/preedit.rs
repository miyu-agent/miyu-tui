//! macOS 自带的「终端」（Terminal.app）画输入法预编辑的毛病（蓝图 `tui.md`「每一帧」，2026-12-02 主人在 Mac 上报）：它把
//! 还没上屏的拼音插进光标那一行画，后面的字（输入框里的提示、右边框、侧边栏）往右挤，挤出窗口的就丢了；拼音上屏、删掉以后
//! 那一行收回来，被挤掉的那几格空着。界面只写变了的格子，以为终端上还是原来的，那几格一直空着。iTerm2、Ghostty、kitty 把
//! 预编辑浮在上面画，不挤。
//!
//! 补救：这个终端里每收到一个按键、一次粘贴（上屏的字就是按键；拼音删光以后按的第一个键也是），下一帧把输入框的每一行和
//! 光标那一行整行重写（`screen::Screen::rewrite_rows`）。只照 `TERM_PROGRAM` 认这一个终端：别的终端不挤，多写的字节没有用；
//! 判法是运行时看环境，Linux 上测得到。拼音删光又没按键的，界面收不到任何东西，补不了，等下一个键。

use ratatui::layout::{Position, Rect};

/// 这个终端会把预编辑插进光标那一行、挤坏那一行：`TERM_PROGRAM` 是 `Apple_Terminal`（macOS 自带的「终端」）。经 SSH
/// 连到别的机器、套了 tmux 的看不出来（`TERM_PROGRAM` 不传过去、换成了 `tmux`），不补。
pub fn squeezes(env: impl Fn(&str) -> Option<String>) -> bool {
    env("TERM_PROGRAM").as_deref() == Some("Apple_Terminal")
}

/// 要整行重写的几行：上一帧输入框（连边框）的每一行，加上光标那一行（抽屉里的搜索框、配置页里正在写的那一格）。
pub fn rows(input: Rect, caret: Position) -> impl Iterator<Item = u16> {
    (input.top()..input.bottom()).chain(std::iter::once(caret.y))
}

#[cfg(test)]
mod tests {
    use ratatui::layout::{Position, Rect};

    use super::{rows, squeezes};

    #[test]
    fn only_apples_terminal_squeezes_the_row() {
        let env = |value: &'static str| {
            move |name: &str| (name == "TERM_PROGRAM").then(|| value.to_string())
        };
        assert!(squeezes(env("Apple_Terminal")));
        assert!(!squeezes(env("iTerm.app")));
        assert!(!squeezes(env("ghostty")));
        assert!(
            !squeezes(|_| None),
            "没有 TERM_PROGRAM 的（Linux 上的多数终端、SSH 过去的）"
        );
    }

    #[test]
    fn the_input_box_rows_and_the_caret_row_are_rewritten() {
        let input = Rect::new(2, 20, 60, 3);
        let got: Vec<u16> = rows(input, Position::new(5, 21)).collect();
        assert_eq!(got, vec![20, 21, 22, 21]);
        let got: Vec<u16> = rows(Rect::default(), Position::new(0, 7)).collect();
        assert_eq!(got, vec![7], "输入框没画出来（配置页开着）：只有光标那一行");
    }
}
