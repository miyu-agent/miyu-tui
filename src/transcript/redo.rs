//! 重做、编辑上一句要的（蓝图 `tui.md`「斜杠命令」`/redo`、「输入框」第 13 条）：开最后一轮的那一句是哪条；说的话、
//! 重做没发出去时，撤掉先画进正文、还没落盘的那句（「输入框」第 12 条）。

use super::{Entry, Kind, Starting, Transcript};
use crate::core::Span;

impl Transcript {
    /// 重做、编辑上一句针对的那一句：没被撤掉的条目里最后一轮中你最后说的那句（核心 UN-2：这一轮进行中又说过、AI 听到了的，
    /// 重做只撤到它、由它重来）。回报叫醒的、手动压缩、清空的那一轮，一轮都没有：`None`（核心只重做人说的话）。
    pub fn last_said(&self) -> Option<&Entry> {
        let shown = || self.entries.iter().filter(|e| !e.hidden);
        let last = shown().filter_map(|e| e.turn).max()?;
        // 别处来的话不算（「别处来的话」第 3 条）。
        shown().rfind(|e| e.kind == Kind::User && e.turn == Some(last) && e.from.is_none())
    }

    /// 重做发出去时先在界面上藏掉要重来的那一截（最后一轮里从那一句起往后）：重发的那句落在它原来的位置，不先在底下闪一下
    /// （核心推来的 `turn.reverted` 照样再藏一次；一起带上的几句核心从最早那句起藏，比这里多不比这里少）。交回藏掉的那一截；
    /// 没有能重做的是 `None`。
    pub fn hide_last_said(&mut self) -> Option<Span> {
        let said = self.last_said()?;
        let seq = said.seq?;
        let span = Span {
            turns: vec![said.turn?],
            from: Some(seq),
            messages: vec![seq],
        };
        self.hide(&span, true);
        Some(span)
    }

    /// 重做没发出去：先藏掉的那一截显示回来。
    pub fn show_span(&mut self, span: &Span) {
        self.hide(span, false);
    }

    /// 没发出去：撤掉最后一条还没落盘（没有序号、没归到哪一轮）的你说的话。
    pub fn drop_unsent(&mut self) {
        self.starting = Starting::No;
        let unsent = self.entries.iter().rposition(|e| {
            e.kind == Kind::User && e.seq.is_none() && e.turn.is_none() && e.from.is_none()
        });
        if let Some(at) = unsent {
            self.entries.remove(at);
            self.removed(at);
        }
    }
}
