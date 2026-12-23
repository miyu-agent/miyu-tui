//! 「文件修改」那一页打开选中的文件、在文件夹里选中它（蓝图 `tui.md`「文件修改」第 2a 条，2026-12-23 主人：「让修改文件的那个记录
//! 功能能直接定位到修改后的文件，例如打开它，打开目录什么的」）：点左边头一行的路径、按 `o` 打开，按 `d` 选中。活在后台做
//! （`launch/opener.rs`），做不成的弹一句。

use std::path::PathBuf;
use std::time::Duration;

use super::App;
use super::seen::Seen;
use crate::changes::Changed;
use crate::launch::opener::{Outcome, What};

impl Seen<'_> {
    /// 参数里写的路径换成真实位置以后的绝对路径：`~/` 换成家目录，相对的照会话的工作区。
    fn real(&self, path: &str) -> PathBuf {
        let home = std::env::home_dir();
        let cwd = super::export::export_dir(self.current_workspace(), home.as_deref());
        let path = crate::local::path(path, home.as_deref(), &cwd);
        // Windows 上顺手把 `/` 换成 `\`（`explorer` 只认它）。
        std::path::absolute(&path).unwrap_or(path)
    }

    /// 这个文件后来删到了回收站：不能开，也不写那两个键。
    pub fn trashed(&self, file: &Changed) -> bool {
        let talk = &self.talk.transcript;
        crate::changes::trashed(talk, &self.config.timeline, &file.path, |p| self.real(p))
    }
}

impl App {
    /// 对选中的文件做 `what`；删到了回收站的不做，照不在了说一句。
    pub(super) fn files_ask(&mut self, what: What) {
        let seen = self.seen();
        let files = crate::changes::of(&seen.talk.transcript, &seen.config.timeline);
        let Some(file) = (self.boxes.files_page.as_ref()).and_then(|p| files.get(p.selected))
        else {
            return;
        };
        let path = seen.real(&file.path);
        if seen.trashed(file) {
            return self.files_said(&path, Outcome::Missing);
        }
        let gap = Duration::from_millis(self.config.layout.double_click_ms);
        self.link.opener.ask(what, path, gap);
    }

    /// 后台做完的：做不成的、改成选中的说一句（叫醒时收，`settings.rs` 的 `woken`）。
    pub(super) fn files_done(&mut self) {
        while let Some((path, outcome)) = self.link.opener.take() {
            self.files_said(&path, outcome);
        }
    }

    pub(super) fn files_said(&mut self, path: &std::path::Path, outcome: Outcome) {
        let words = &self.config.text.files;
        let said = match outcome {
            Outcome::Done => return,
            Outcome::Selected => words.selected.clone(),
            Outcome::Missing => {
                (self.config.text.open.missing).replace("{path}", &path.display().to_string())
            }
            Outcome::Nothing => {
                (self.config.text.shown.no_program).replace("{path}", &path.display().to_string())
            }
        };
        self.hint(said, false);
    }
}
