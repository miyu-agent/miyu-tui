//! 到点交进来的那一句（循环、AI 挂的定时触发）：照别处来的话画；旧日志里长期目标自己开一轮的那一句：收成暗色一行。

use super::{Entry, Kind, Transcript};

impl Transcript {
    /// 循环、AI 挂的定时触发到点交进来的那一句（序号 `seq`）落了盘：照别处来的话画（`ui/foreign_rows.rs`），左边灰竖线、暗字
    /// 「来处 · 那一句」，点开看全文；开轮时照序号归到那一轮（2026-11-22 主人：「原先不是类似用户消息的形式吗？tui 的话左侧
    /// 竖线是灰色的」，照 LiteMiyu）。
    pub(super) fn wake(&mut self, seq: u64, from: String, text: String) {
        self.finish_segment();
        let id = self.fresh_id();
        self.entries.push(Entry {
            seq: Some(seq),
            from: Some(from),
            ..Entry::new(id, Kind::User, text)
        });
    }

    /// 旧日志里长期目标自己开一轮的那一句（序号 `seq`）落了盘：暗色一行（`text` 连记号，「● 自动继续的一轮」），原文不露；
    /// 序号记上，开轮时照它归到那一轮、撤销跟着藏（`turn.rs`）。
    pub(super) fn continued(&mut self, seq: u64, text: String) {
        self.finish_segment();
        let id = self.fresh_id();
        self.entries.push(Entry {
            seq: Some(seq),
            ..Entry::new(id, Kind::Note, text)
        });
    }
}
