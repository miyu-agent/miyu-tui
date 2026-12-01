//! 发错了马上 Ctrl+C（图纸 `shellhook.md`「say」第 7 条，2026-12-02 主人定；同全屏「按键」`Esc` 那条「她还没开始做事就被
//! 打断……撤掉这一轮」）：AI 还没开始做事（没说一个字、没调工具，只在等模型或只在思考；判法同全屏，
//! `Transcript::started_work`）就被打断的，等这一轮结束撤掉它（`session.revert`）；这句话新开了会话的（核心回 `created`、
//! `renewed`），撤完连会话一起删（`session.delete`），会话列表里不留。还没开轮就按的，开轮马上打断、照样撤；还没发出去就按的
//! 不发了，新开的会话照样删。核心拒了的不报错，照旧收工。

use serde_json::json;

use super::Turn;
use crate::core::{Command, Core, Update};

/// `session.revert` 的回应认它（`Command::Ask` 的编号，接着 `turn.rs` 那几个）。
const REVERT_TAG: u64 = 4;
/// 同上：`session.delete`。
const DELETE_TAG: u64 = 5;

/// 撤这一轮走到哪一步。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Takeback {
    /// 不撤。
    #[default]
    No,
    /// 还没发出去就按了：不发了，问到终端会话以后（本来要发的时候）看删不删。
    Unsent,
    /// 发出去了、还没开轮：这一轮一开就打断。
    OnStart,
    /// 打断了，等这一轮结束。
    Interrupting,
    /// 撤销发出去了，等回应。
    Reverting,
    /// 删会话发出去了，等回应。
    Deleting,
}

impl Takeback {
    /// 撤着：这一轮结束了也先不收工。
    pub fn holding(self) -> bool {
        self != Takeback::No
    }

    /// 还没发出去就按了：那句话不发。
    pub fn unsent(self) -> bool {
        self == Takeback::Unsent
    }
}

impl Turn {
    /// 按了 Ctrl+C（不在整理）：打断这一轮，还没开始做事的记下要撤。交回要不要马上收工（再按一下的不等了；不撤的、还没开轮的
    /// 照原来当场收）。
    pub(super) fn ctrl_c(&mut self, core: &Core) -> bool {
        if self.interrupted {
            return true;
        }
        self.interrupted = true;
        if !self.takes_back() {
            if self.ours.is_none() {
                return true;
            }
            core.send(Command::Interrupt { send: false });
            return false;
        }
        match (self.sent, self.ours) {
            (false, _) => self.takeback = Takeback::Unsent,
            (true, None) => self.takeback = Takeback::OnStart,
            (true, Some(_)) => {
                if !self.transcript.started_work() {
                    self.takeback = Takeback::Interrupting;
                }
                core.send(Command::Interrupt { send: false });
            }
        }
        false
    }

    /// 这一句撤得了：说的一句话（不是 `/edit` 重来、`/redo`、交给核心的斜杠命令、`/compact`，也不是接上回报叫醒的那一轮）。
    fn takes_back(&self) -> bool {
        !self.said.is_empty()
            && !self.redo
            && !self.bare_redo
            && !self.slash
            && !self.manual
            && self.compact.is_none()
    }

    /// 还没发出去就按了、到了本来要发的时候（问到了终端会话，或者问不到）：新开的会话删掉，别的收工。
    pub(super) fn drop_unsent(&mut self, core: &Core) {
        self.pending = None;
        self.delete_or_finish(core);
    }

    /// 撤完了（或者没发出去）：这句话新开了会话的删掉，别的收工。
    fn delete_or_finish(&mut self, core: &Core) {
        match self
            .transcript
            .session
            .clone()
            .filter(|_| self.terminal.fresh)
        {
            Some(session) => {
                self.takeback = Takeback::Deleting;
                core.send(Command::Ask {
                    tag: DELETE_TAG,
                    method: "session.delete",
                    params: json!({ "session": session }),
                });
            }
            None => self.finish_takeback(),
        }
    }

    fn finish_takeback(&mut self) {
        self.takeback = Takeback::No;
        self.done = true;
    }

    /// 撤销、删会话的回应：收下交回 `true`（核心拒了的不报错，照旧收工）。
    pub(super) fn takeback_answer(&mut self, update: &Update, core: &Core) -> bool {
        let Update::Answer { tag, result } = update else {
            return false;
        };
        match (*tag, self.takeback) {
            (REVERT_TAG, Takeback::Reverting) if result.is_ok() => self.delete_or_finish(core),
            (REVERT_TAG, Takeback::Reverting) | (DELETE_TAG, Takeback::Deleting) => {
                self.finish_takeback();
            }
            (REVERT_TAG | DELETE_TAG, _) => {}
            _ => return false,
        }
        true
    }

    /// 每收一条以后：记着「开轮就打断」的这一轮开了就打断；打断了的这一轮结束了发撤销。
    pub(super) fn takeback_step(&mut self, core: &Core) {
        match self.takeback {
            Takeback::OnStart if self.ours.is_some() => {
                self.takeback = if self.transcript.started_work() {
                    Takeback::No
                } else {
                    Takeback::Interrupting
                };
                core.send(Command::Interrupt { send: false });
            }
            Takeback::Interrupting if self.ours.is_some() && self.transcript.running.is_none() => {
                self.takeback = Takeback::Reverting;
                let session = self.transcript.session.clone();
                core.send(Command::Ask {
                    tag: REVERT_TAG,
                    method: "session.revert",
                    params: json!({ "session": session }),
                });
            }
            _ => {}
        }
    }
}
