//! 焦点往下走（蓝图 `tui.md`「后台命令、子代理和侧边栏」第 2、6 条）：输入框 → 框下面那一行的按钮
//! （有几个时 `←` `→` 在它们之间换，现在只有后台按钮）→ 子代理状态行；`↑` 往回走。按钮、行没了就退回。

/// 焦点在哪。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Focus {
    /// 输入框。
    #[default]
    Input,
    /// 框下面那一行的一个按钮。
    Footer(Button),
    /// 子代理状态行的第几个子代理。
    Agent(usize),
}

/// 框下面那一行的按钮。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    /// 「N 个后台命令」。
    Background,
}

/// 这一刻能去的地方：框下面那一行的按钮（从左到右），子代理有几行。
#[derive(Debug, Clone, Copy)]
pub struct Stops<'a> {
    /// 按钮，从左到右。
    pub buttons: &'a [Button],
    /// 子代理状态行有几个子代理。
    pub agents: usize,
}

impl Focus {
    /// 按 `↓`：输入框到第一个按钮（没有按钮到第一个子代理），按钮到第一个子代理，子代理往下一个。
    pub fn down(self, stops: Stops) -> Self {
        let first_agent = (stops.agents > 0).then_some(Self::Agent(0));
        match self {
            Self::Input => stops
                .buttons
                .first()
                .map(|b| Self::Footer(*b))
                .or(first_agent)
                .unwrap_or(self),
            Self::Footer(_) => first_agent.unwrap_or(self),
            Self::Agent(i) => Self::Agent((i + 1).min(stops.agents.saturating_sub(1))),
        }
    }

    /// 按 `↑`：子代理往上一个，第一个子代理回到第一个按钮（没有按钮回输入框），按钮回输入框。
    pub fn up(self, stops: Stops) -> Self {
        match self {
            Self::Agent(i) if i > 0 => Self::Agent(i - 1),
            Self::Agent(_) => stops
                .buttons
                .first()
                .map_or(Self::Input, |b| Self::Footer(*b)),
            _ => Self::Input,
        }
    }

    /// 按 `←`、`→`：在按钮之间换，到头就停。
    pub fn side(self, stops: Stops, right: bool) -> Self {
        let Self::Footer(b) = self else {
            return self;
        };
        let at = stops.buttons.iter().position(|x| *x == b).unwrap_or(0);
        let next = if right {
            (at + 1).min(stops.buttons.len().saturating_sub(1))
        } else {
            at.saturating_sub(1)
        };
        stops.buttons.get(next).map_or(self, |b| Self::Footer(*b))
    }

    /// 按钮、行没了：退到还在的地方。
    pub fn settle(self, stops: Stops) -> Self {
        match self {
            Self::Footer(b) if !stops.buttons.contains(&b) => stops
                .buttons
                .first()
                .map_or(Self::Input, |b| Self::Footer(*b)),
            Self::Agent(_) if stops.agents == 0 => Self::Input,
            Self::Agent(i) => Self::Agent(i.min(stops.agents - 1)),
            _ => self,
        }
    }
}

/// 子代理状态行露着的那一截从列着的第几个子代理起（2026-12-07 验收：20 个子代理时焦点停在第 5 个、后面的选不到也停不了）。
/// 一共 `count` 个、最多露 `most` 行，`top` 是记着的（上一次挪焦点、滚轮以后的）：先限在不露出空行的范围里，焦点停在
/// 一个子代理上的，再挪到刚好露出它（往下走过露着的最后一行，整块往下滚一行；往上同理）。画、点、按键都照它算，对得上。
pub fn agent_top(top: usize, focus: Focus, count: usize, most: usize) -> usize {
    if most == 0 {
        return 0;
    }
    let top = top.min(count.saturating_sub(most));
    match focus {
        // 第 0 行是主会话，一直露着；子代理从第 1 行起，列着的第 `i - 1` 个。
        Focus::Agent(i) if i > 0 && i - 1 < top => i - 1,
        Focus::Agent(i) if i > top + most => i - most,
        _ => top,
    }
}

#[cfg(test)]
mod tests {
    use super::{Button, Focus, Stops, agent_top};

    #[test]
    fn the_shown_agent_rows_follow_the_focus() {
        // 20 个、露 5 行：焦点在前 5 个里不滚，走到第 6 个整块往下滚一行，到第 20 个露最后 5 个。
        assert_eq!(agent_top(0, Focus::Agent(5), 20, 5), 0);
        assert_eq!(agent_top(0, Focus::Agent(6), 20, 5), 1);
        assert_eq!(agent_top(1, Focus::Agent(20), 20, 5), 15);
        // 往上：走到露着的第一行上面，整块往上滚一行；主会话那一行、输入框不挪。
        assert_eq!(agent_top(15, Focus::Agent(15), 20, 5), 14);
        assert_eq!(agent_top(15, Focus::Agent(0), 20, 5), 15);
        assert_eq!(agent_top(15, Focus::Input, 20, 5), 15);
        // 子代理少了：不露出空行。
        assert_eq!(agent_top(15, Focus::Input, 7, 5), 2);
        assert_eq!(agent_top(3, Focus::Input, 4, 5), 0);
    }

    #[test]
    fn down_goes_input_then_the_button_then_agents_and_up_comes_back() {
        let bg = [Button::Background];
        let s = Stops {
            buttons: &bg,
            agents: 2,
        };
        let f = Focus::Input.down(s);
        assert_eq!(f, Focus::Footer(Button::Background));
        assert_eq!(f.side(s, true), f, "只有一个按钮：← → 不动");
        assert_eq!(f.side(s, false), f);
        let a = f.down(s);
        assert_eq!(a, Focus::Agent(0));
        assert_eq!(a.down(s).down(s), Focus::Agent(1), "到最后一个就停");
        assert_eq!(Focus::Agent(1).up(s), Focus::Agent(0));
        assert_eq!(a.up(s), Focus::Footer(Button::Background));
        assert_eq!(f.up(s), Focus::Input);
    }

    #[test]
    fn with_no_buttons_down_goes_straight_to_the_agents() {
        let s = Stops {
            buttons: &[],
            agents: 1,
        };
        assert_eq!(Focus::Input.down(s), Focus::Agent(0));
        assert_eq!(Focus::Agent(0).up(s), Focus::Input);
        let none = Stops {
            buttons: &[],
            agents: 0,
        };
        assert_eq!(
            Focus::Input.down(none),
            Focus::Input,
            "什么都没有：留在输入框"
        );
    }

    #[test]
    fn a_gone_button_or_row_falls_back() {
        let none = Stops {
            buttons: &[],
            agents: 0,
        };
        assert_eq!(
            Focus::Footer(Button::Background).settle(none),
            Focus::Input,
            "按钮没了"
        );
        assert_eq!(Focus::Agent(3).settle(none), Focus::Input);
        let two = Stops {
            buttons: &[],
            agents: 2,
        };
        assert_eq!(Focus::Agent(5).settle(two), Focus::Agent(1));
    }
}
