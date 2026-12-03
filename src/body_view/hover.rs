//! 悬停跟着行走（rc.11 实测：指针停在行内链接上按 PgDn，链接滚走了、指针没动，底栏照旧写那个地址；流式出字时一直写着
//! 早已滚出屏幕的地址到这一轮结束）：指针停在哪一格记着，每帧排好行以后照它重算悬在哪一样、哪个链接上（`ui/body.rs`）。

use super::BodyView;

impl BodyView {
    /// 照记着的指针重算悬停：指针下面换了行、换了字的跟着换，不在正文上、底下没有链接的放掉。
    pub fn rehover(&mut self) {
        let at = self
            .pointer
            .and_then(|(column, row)| self.point(column, row));
        self.hover = at.and_then(|(r, _)| self.rows.get(r)?.target);
        self.hover_link = at.and_then(|p| self.link_at(p));
    }

    /// 指针离开了正文（挪到输入框、左边的空白这些地方）：悬停都放掉，之后翻页、出字也不再按旧的位置找回来。
    pub fn unhover(&mut self) {
        self.pointer = None;
        self.hover = None;
        self.hover_link = None;
    }
}
