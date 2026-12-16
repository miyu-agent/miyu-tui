//! 撤销说明那一行（蓝图 `tui.md`「正文」第 5、6 条）：看着撤的照撤销的回应画；补发时没有回应，照补发来的事件画
//! （`core/replay.rs` 的 `Push::UndoLine`、`UndoGone`）。

use super::{Kind, Transcript};
use crate::core::{Report, Span};

impl Transcript {
    /// 撤掉、恢复的那一截的条目藏起来、显示回来（从 `mod.rs` 挪过来）。撤整轮的照轮；只撤你最近说的一句的（核心 UN-2），
    /// 第一轮里从那几句中最早的一条起往后的条目（AI 听到以后的回答、工具、压缩）都算，前面的留着：条目照日志的先后排，
    /// 只有你说的话带序号，所以照那一句在正文里的位置分（那一刻以前派出去、以后才回来的结果在它前面那一条里，跟着留着）。
    pub(super) fn hide(&mut self, span: &Span, hidden: bool) {
        let first = span.from.and(span.turns.first().copied());
        let start = first.and_then(|_| {
            self.entries.iter().position(|e| {
                e.kind == Kind::User && e.seq.is_some_and(|s| span.messages.contains(&s))
            })
        });
        // 别处来的话撤销不带走它（「别处来的话」第 3 条）。
        for (at, entry) in self.entries.iter_mut().enumerate() {
            let Some(turn) = entry.turn.or(entry.covers).filter(|_| entry.from.is_none()) else {
                continue;
            };
            let covered = if Some(turn) == first {
                start.is_some_and(|s| at >= s)
            } else {
                span.turns.contains(&turn)
            };
            if covered {
                entry.hidden = hidden;
            }
        }
    }

    /// 最后一条记在在跑的那一轮名下（抽屉了结的结果：回答了的提问那一块、「不允许」那一行，`app/drawer.rs` 的
    /// `report_into`）：撤掉这一轮时跟着藏、恢复时跟着回来（[`Transcript::hide`]）。没在跑的不记。原来这两样不带轮次，
    /// 撤销以后照样留在正文里（同 LiteMiyu `dd889d8`）。
    pub fn tie_last_to_turn(&mut self) {
        let turn = self.turn;
        if let Some(last) = self.entries.last_mut().filter(|_| turn.is_some()) {
            last.turn = turn;
        }
    }

    /// 画一行撤销说明：全文照回应的 `said`（核心 UN-2 起是撤掉的那一句全文）；补发来的没有回应，照条目找：只撤一句的是那几句
    /// （一句一行），撤整轮的是第一轮里你说的第一句。这一行的字也是放回输入框的字（`app/updates.rs`）。
    pub(super) fn undo_line(&mut self, report: Report) {
        let said = report
            .said
            .clone()
            .filter(|s| !s.is_empty())
            .or_else(|| self.reverted_said())
            .unwrap_or_default();
        self.note(Kind::Undo, said);
        if let Some(last) = self.entries.last_mut() {
            last.undo = Some(report);
        }
    }

    /// 最近一次撤掉的那一句（几句的一句一行）：照条目找，没有的是 `None`。
    fn reverted_said(&self) -> Option<String> {
        let said: Vec<&str> = self.reverted_mine().map(|e| e.text.as_str()).collect();
        (!said.is_empty()).then(|| said.join("\n"))
    }

    /// 最近一次撤掉的那几句带的块（粘贴块、文件块、附件），照先后：撤销放回输入框时照它们拼回块、放回附件（`app/updates.rs`，
    /// 「输入框」第 7 条）。
    pub fn reverted_chips(&self) -> Vec<super::Chip> {
        self.reverted_mine()
            .flat_map(|e| e.pasted.iter().cloned())
            .collect()
    }

    /// 最近一次撤掉的、你说的那几句：只撤一句的照序号找那几句，撤整轮的是第一轮里你说的第一句。
    fn reverted_mine(&self) -> Box<dyn Iterator<Item = &super::Entry> + '_> {
        let span = &self.reverted;
        let mine = |e: &&super::Entry| e.kind == Kind::User && e.from.is_none();
        let said = self.entries.iter().filter(mine);
        if span.from.is_some() {
            return Box::new(said.filter(|e| e.seq.is_some_and(|s| span.messages.contains(&s))));
        }
        Box::new(
            said.filter(|e| e.turn.is_some_and(|t| span.turns.contains(&t)))
                .take(1),
        )
    }

    /// 恢复、重做：去掉最近那一行撤销说明，不另写一句。
    pub(super) fn undo_gone(&mut self) {
        if let Some(i) = self.entries.iter().rposition(|e| e.kind == Kind::Undo) {
            self.entries.remove(i);
            self.removed(i);
        }
    }
}
