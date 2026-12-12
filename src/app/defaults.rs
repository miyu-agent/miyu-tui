//! `/model`、`/effort`、`/preset`、`/persona` 共用的选择规矩（照 LiteMiyu PK-1 / PK-2 / PK-3）：
//!
//! - `Enter` 切换当前会话并设为默认；
//! - 「只切换当前会话」的键：`Ctrl+S` 几个框都认；`s` 在不能打字的框（`/effort`、`/preset`、`/persona`）里认，
//!   `/model` 里只在 Vim 键位下、没在打搜索的字时认（平常键位下打字就是搜索，`s` 是字）。
//! - 带参数直达命令（`/model 名字`、`/effort 档位`、`/preset 名字`、`/persona 名字`）的效果照 [`ARGUMENT_SETS_DEFAULT`]。

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// `/model 名字`、`/effort 档位`、`/preset 名字`、`/persona 名字` 带参数直接切换时算哪一种：`true` 同回车（切换并设默认）。
pub const ARGUMENT_SETS_DEFAULT: bool = true;

/// 这一下是不是「只切换当前会话」：`Ctrl+S` 一律是；`s`（不带别的键）只在 `letters` 时是（不能打字的框，或 `/model`
/// 在 Vim 键位下没在打搜索的字）。
pub fn only_switch(key: KeyEvent, letters: bool) -> bool {
    match key.code {
        KeyCode::Char('s' | 'S') if key.modifiers.contains(KeyModifiers::CONTROL) => true,
        KeyCode::Char('s') => letters && key.modifiers.is_empty(),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    use super::only_switch;

    #[test]
    fn ctrl_s_always_switches_only_and_s_only_where_letters_are_not_typed() {
        let ctrl = KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL);
        let plain = KeyEvent::new(KeyCode::Char('s'), KeyModifiers::NONE);
        let alt = KeyEvent::new(KeyCode::Char('s'), KeyModifiers::ALT);
        assert!(only_switch(ctrl, false) && only_switch(ctrl, true));
        assert!(only_switch(plain, true));
        assert!(!only_switch(plain, false));
        assert!(!only_switch(alt, true));
        assert!(!only_switch(
            KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE),
            true
        ));
    }
}
