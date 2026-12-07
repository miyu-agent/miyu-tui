//! 报完了又被叫醒的子代理（蓝图 `tui.md`「后台命令、子代理和侧边栏」第 6 条，2026-12-07 实测）：子代理报完以后，它的会话
//! 又开了一轮（别的会话给它留言、它自己的后台命令结束、人切进去对它说话），核心不会在派它的会话那边再推「派出去了」。原来
//! 状态行里它一直写「已停止」「完成」、用时不涨、按 `x` 停不掉，派它的会话的「（+N）」也少算它。改成照它的会话自己的忙闲认
//! （同 LiteMiyu：它的引擎叫醒时只推「一轮开了」）：报完以后才开的一轮当在跑，那一轮结束了照旧当报完。

use std::time::Instant;

use super::{Job, JobKind, JobState};

impl Job {
    /// 照它的会话这时的忙闲跟上：`turn` 是它的会话在跑的那一轮开始的时刻，没在跑是 `None`。
    ///
    /// 报完以后才开的一轮当在跑（报完时还没收尾的那一轮不算：回报和那一轮的收尾谁先到都有可能）；叫醒的那一轮结束了照旧当
    /// 报完，结局照报完时的（叫醒以后按 `x` 停的写「已停止」），用时停在这一刻。
    pub fn follow(&mut self, turn: Option<Instant>, now: Instant) {
        match (turn, self.woke) {
            (Some(at), None)
                if self.kind == JobKind::Agent
                    && !self.running()
                    && self.heard_end.is_some_and(|heard| at >= heard) =>
            {
                self.woke = Some(self.state);
                self.state = JobState::Running;
                self.ended = None;
            }
            (None, Some(state)) => {
                self.state = state;
                self.ended = Some(now);
                self.woke = None;
            }
            _ => {}
        }
    }

    /// 按 `x`、两下 `Esc` 停叫醒的这一轮：核心那边这个任务已经结束了，`job.stop` 不认，要打断它的会话这一轮。结束了写
    /// 「已停止」。交回要打断的会话；不是叫醒的交回 `None`（照旧 `job.stop`）。
    pub fn halt_woken(&mut self) -> Option<String> {
        self.woke?;
        self.woke = Some(JobState::Stopped);
        self.session.clone()
    }
}

#[cfg(test)]
mod tests;
