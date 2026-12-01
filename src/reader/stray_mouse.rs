//! 拆散成按键的鼠标上报认回鼠标（蓝图 `tui.md`「她的回答：Markdown」第 10 条）：终端报鼠标用 SGR 写法
//! `ESC [ < 按键 ; 列 ; 行 M`（松开是小写 `m`），crossterm 整串读到才认得成鼠标。整串没一起读到，就拆成一个个按键：
//! 2026-12-01 主人在 Windows Terminal、PowerShell 里点界面，输入框里出现 `[<35;11;23M[<35;10;23M`（35 是不按键移动）。
//! 打头的 `ESC` 可能读丢了（Windows 上开着「虚拟终端输入」时读不到，`theme/terminal_colors/answer.rs`）、读成单独的 `Esc`
//! （Unix 上 `ESC` 刚好落在一次读的末尾），或者和 `[` 一起读成 Alt+`[`。这里照这一串认：`Esc`、`[`、Alt+`[` 打头就先攒着，
//! 攒成整串的换成鼠标事件；中途来了别的、[`WAIT`](super::replies::WAIT) 里没有下一个的，是人按的，攒着的照原样放回。
//! 按键松开的事件（Windows 上每个字都有）夹在中间不算断。

use ratatui::crossterm::event::{
    Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};

/// 一串最多攒多少个字（`<` 以后）：三个数加两个分号，再长的不是鼠标上报。
const LONGEST: usize = 24;

/// 攒到了哪一步。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// 收到了 `Esc`，等 `[`。
    Esc,
    /// 收到了 `[`，等 `<`。
    Bracket,
    /// 收到了 `<`，攒数和分号，等 `M`、`m`。
    Body,
}

/// 正在攒的那一串。
#[derive(Default)]
pub struct StrayMouse {
    /// 攒着的原样的事件（不是鼠标上报时放回去）。
    held: Vec<Event>,
    /// `<` 以后攒着的字。
    body: String,
    /// 攒到了哪一步；没在攒是 `None`。
    step: Option<Step>,
    /// 刚认回一个鼠标：收尾那个字（`M`、`m`）随后松开的事件也不交。
    ended: Option<char>,
}

impl StrayMouse {
    /// 在攒：读的那一头要照 `WAIT` 等，等不到的 [`StrayMouse::expire`]。
    pub fn holding(&self) -> bool {
        self.step.is_some()
    }

    /// 读到一个事件：交回该往下交的（攒着的时候是空的）。
    pub fn feed(&mut self, event: Event) -> Vec<Event> {
        let key = match &event {
            Event::Key(key) => *key,
            _ => {
                self.ended = None;
                return self.give_up(event);
            }
        };
        if key.kind == KeyEventKind::Release {
            if let Some(end) = self.ended.take()
                && key.code == KeyCode::Char(end)
            {
                return Vec::new();
            }
            // 松开的不推进也不打断：攒着的一起攒，没在攒的照交。
            if self.step.is_some() {
                self.held.push(event);
                return Vec::new();
            }
            return vec![event];
        }
        self.ended = None;
        let next = match (self.step, key.code) {
            (None, KeyCode::Esc) if key.modifiers.is_empty() => Some(Step::Esc),
            (None, KeyCode::Char('[')) if typed(key) || key.modifiers == KeyModifiers::ALT => {
                Some(Step::Bracket)
            }
            (Some(Step::Esc), KeyCode::Char('[')) if typed(key) => Some(Step::Bracket),
            (Some(Step::Bracket), KeyCode::Char('<')) if typed(key) => Some(Step::Body),
            (Some(Step::Body), KeyCode::Char(c))
                if typed(key) && (c.is_ascii_digit() || c == ';') && self.body.len() < LONGEST =>
            {
                self.body.push(c);
                Some(Step::Body)
            }
            (Some(Step::Body), KeyCode::Char(c @ ('M' | 'm'))) if typed(key) => {
                let mouse = sgr(&self.body, c == 'M');
                if let Some(mouse) = mouse {
                    self.reset();
                    self.ended = Some(c);
                    return vec![Event::Mouse(mouse)];
                }
                None
            }
            _ => None,
        };
        match next {
            Some(step) => {
                self.step = Some(step);
                self.held.push(event);
                Vec::new()
            }
            None => self.give_up(event),
        }
    }

    /// 等不到下一个了：是人按的，攒着的照原样交回。
    pub fn expire(&mut self) -> Vec<Event> {
        let held = std::mem::take(&mut self.held);
        self.reset();
        held
    }

    /// 这一个接不上：攒着的照原样放回，这一个从头再认（它自己可能是下一串的头）。
    fn give_up(&mut self, event: Event) -> Vec<Event> {
        if self.step.is_none() {
            return vec![event];
        }
        let mut out = self.expire();
        out.extend(self.feed(event));
        out
    }

    fn reset(&mut self) {
        self.held.clear();
        self.body.clear();
        self.step = None;
    }
}

/// 照字打进来的（没有修饰键，或者只有 Shift：`<`、`M` 要按 Shift）。
fn typed(key: KeyEvent) -> bool {
    (key.modifiers - KeyModifiers::SHIFT).is_empty()
}

/// `按键;列;行` 换成鼠标事件（照 crossterm 自己认 SGR 的规矩）：低两位是哪个键（3 是没按），加 4、8、16 是 Shift、Alt、Ctrl，
/// 加 32 是在动，64 起是滚轮；列、行从 1 数起。`press` 是大写 `M`（按下、动），小写 `m` 是松开。认不成的是 `None`。
fn sgr(body: &str, press: bool) -> Option<MouseEvent> {
    let mut numbers = body.split(';').map(|n| n.parse::<u16>().ok());
    let (code, column, row) = (numbers.next()??, numbers.next()??, numbers.next()??);
    if numbers.next().is_some() || column == 0 || row == 0 {
        return None;
    }
    let mut modifiers = KeyModifiers::NONE;
    for (bit, modifier) in [
        (4, KeyModifiers::SHIFT),
        (8, KeyModifiers::ALT),
        (16, KeyModifiers::CONTROL),
    ] {
        if code & bit != 0 {
            modifiers |= modifier;
        }
    }
    let button = match code & 0b11 {
        0 => Some(MouseButton::Left),
        1 => Some(MouseButton::Middle),
        2 => Some(MouseButton::Right),
        _ => None,
    };
    let kind = if code & 64 != 0 {
        match code & 0b11 {
            0 => MouseEventKind::ScrollUp,
            1 => MouseEventKind::ScrollDown,
            2 => MouseEventKind::ScrollLeft,
            _ => MouseEventKind::ScrollRight,
        }
    } else if code & 32 != 0 {
        button.map_or(MouseEventKind::Moved, MouseEventKind::Drag)
    } else {
        let button = button.unwrap_or(MouseButton::Left);
        if press {
            MouseEventKind::Down(button)
        } else {
            MouseEventKind::Up(button)
        }
    };
    Some(MouseEvent {
        kind,
        column: column - 1,
        row: row - 1,
        modifiers,
    })
}

#[cfg(test)]
mod tests;
