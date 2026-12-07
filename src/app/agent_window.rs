//! 子代理状态行露着的那一截（蓝图 `tui.md`「后台命令、子代理和侧边栏」第 6 条）：最多露 `layout.json` 的 `agent_rows`
//! 行，焦点能走到每一个子代理，露着的跟着焦点滚；滚轮在这一块上滚它（2026-12-07 验收：20 个子代理时焦点停在第 5 个，
//! 「还有 15 个」进不去、滚轮没用，后面的看不了也停不了）。

use super::App;
use crate::focus::Focus;

impl App {
    /// 焦点挪了以后：露着的那一截照焦点滚到刚好露出它，记下来，滚轮从这里接着滚。
    pub(super) fn follow_agent_focus(&mut self) {
        self.typing.agents_top = self.seen().agents_top();
    }

    /// 滚轮在状态行上：露着的那一截滚一行，到头停。焦点停在子代理上、被滚出去了的，拉到露着的那一截靠它的那一头：不然画
    /// 的时候又照焦点滚回去，滚轮等于没用；按 `Enter`、`x` 也只对露着的那一行。
    pub(super) fn scroll_agents(&mut self, down: bool) {
        let count = self.talk.listed_agents().len();
        let most = self.config.layout.agent_rows;
        let top = self.seen().agents_top();
        let top = if down {
            (top + 1).min(count.saturating_sub(most))
        } else {
            top.saturating_sub(1)
        };
        if let Focus::Agent(i) = self.seen().focus()
            && i > 0
            && most > 0
        {
            self.typing.focus = Focus::Agent((i - 1).clamp(top, top + most - 1) + 1);
        }
        self.typing.agents_top = top;
    }

    /// 状态行第 `row` 行（第 0 行是空行，第 1 行主会话）是列着的第几个子代理；主会话、空行、「还有 N 个」那一行不是。
    pub(super) fn agent_at_row(&self, row: usize) -> Option<usize> {
        let count = self.talk.listed_agents().len();
        let shown = count.min(self.config.layout.agent_rows);
        let at = row.checked_sub(2).filter(|at| *at < shown)?;
        Some(self.seen().agents_top() + at)
    }
}
