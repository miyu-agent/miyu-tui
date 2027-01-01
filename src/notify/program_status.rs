//! 程序状态（蓝图 `tui.md`「系统通知」第 10 条，issue #545）：照公开的 Program Status Protocol（OSC 7501）把在做、在等、出错、
//! 空闲写给终端。协议说不认得的终端会略过，不用先问，所以不认是哪个终端，一律写。

/// 现在的状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// 在做：一轮在跑。
    Working,
    /// 在等你：抽屉开着，等的是哪一种。
    Blocked(Wait),
    /// 出错停下了，到下一轮开始、换了会话为止。
    Failed,
    /// 空闲：等你打字。
    Idle,
}

/// 在等你做什么。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wait {
    /// 确认。
    Approval,
    /// 回答提问。
    Answer,
}

/// 清掉这个终端记着的状态：让出终端（退出、崩了、Ctrl+Z）时写（`modes.rs`）。
pub const CLEAR: &[u8] = b"\x1b]7501;state=clear\x1b\\";

/// 写给终端的状态：一样的不再写。
#[derive(Debug, Default)]
pub struct ProgramStatus {
    last: Option<State>,
}

impl ProgramStatus {
    /// 状态变了的交回要写的那一句。
    pub fn report(&mut self, state: State) -> Option<String> {
        if self.last == Some(state) {
            return None;
        }
        self.last = Some(state);
        self.again()
    }

    /// 现在这一种再写一遍：终端让出去过，它记着的清掉了。
    pub fn again(&self) -> Option<String> {
        self.last.map(sequence)
    }
}

/// 一整句。每一句整份换掉终端记着的，所以 `app` 每次都带；等什么只写种类，不写问的原文（屏幕可能被别人看到，同通知的正文）。
fn sequence(state: State) -> String {
    let fields = match state {
        State::Working => "state=working",
        State::Blocked(Wait::Approval) => "state=blocked:kind=permission",
        State::Blocked(Wait::Answer) => "state=blocked:kind=question",
        State::Failed => "state=error",
        State::Idle => "state=idle",
    };
    format!("\x1b]7501;{fields}:app=miyu\x1b\\")
}

#[cfg(test)]
mod tests {
    use super::{ProgramStatus, State, Wait};

    #[test]
    fn every_change_is_written_once_with_what_it_waits_for() {
        let mut status = ProgramStatus::default();
        assert_eq!(status.again(), None, "还没报过的没有可重写的");
        let wrote: Vec<Option<String>> = [
            State::Idle,
            State::Idle,
            State::Working,
            State::Blocked(Wait::Approval),
            State::Blocked(Wait::Answer),
            State::Failed,
        ]
        .map(|state| status.report(state))
        .into();
        let line = |fields: &str| Some(format!("\x1b]7501;{fields}:app=miyu\x1b\\"));
        assert_eq!(
            wrote,
            [
                line("state=idle"),
                None,
                line("state=working"),
                line("state=blocked:kind=permission"),
                line("state=blocked:kind=question"),
                line("state=error"),
            ]
        );
        assert_eq!(status.again(), line("state=error"), "拿回终端再写一遍");
    }
}
