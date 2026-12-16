//! 粘贴和复制（蓝图 `tui.md`「按键」`Ctrl+V`、「输入框」第 11、12 条、「斜杠命令」`/copy`）：粘进来的字去哪、剪贴板里
//! 的图收成附件，附件怎么编号、发出去在正文里记成什么，复制以后提示一句。

use super::App;
use crate::clipboard;
use crate::config::Config;
use crate::input::{AttachKind, AttachRule, Draft};
use crate::transcript::Chip;

/// 剪贴板里的截图算哪一种附件（`attachments.json` 里的名字）。
pub(super) const IMAGE: &str = "image";

/// 照配置定附件的规矩：每一种认哪些扩展名、文件块上的名字最多几列（`attachments.json`），块上写什么（`attach`）。
pub(crate) fn attach_rule(config: &Config) -> AttachRule {
    let words = &config.text.attach;
    let kinds = config.attachments.kinds.iter().map(|k| AttachKind {
        name: k.name.clone(),
        extensions: k.extensions.clone(),
        label: words.labels.get(&k.name).cloned().unwrap_or_default(),
    });
    AttachRule {
        kinds: kinds.collect(),
        file: words.file.clone(),
        folder: words.folder.clone(),
        name_cols: config.attachments.file_name_cols,
    }
}

/// 发出去的一句在正文里记成的块：块上的字、原文，附件另记种类（「正文」第 2 条、「输入框」第 12 条）。
pub(super) fn chips(draft: &Draft) -> Vec<Chip> {
    draft
        .blocks
        .iter()
        .filter(|b| !b.is_skill(&draft.text[b.start..b.end]))
        .map(|b| Chip {
            label: draft.text[b.start..b.end].to_string(),
            full: b.text.clone(),
            kind: b.attachment.as_ref().map(|a| a.kind.clone()),
            file: b.opens().map(std::path::Path::to_path_buf),
            note: None,
            kept: b.attachment.as_ref().and_then(|a| a.kept.clone()),
        })
        .collect()
}

/// 被退回的一句拼回输入框用的粘贴块：附件不跟着回来，块上的字照字留着（「输入框」第 12 条）。
pub(super) fn pasted(chips: Vec<Chip>) -> Vec<(String, std::sync::Arc<str>)> {
    chips
        .into_iter()
        .filter(|c| !c.attachment())
        .map(|c| (c.label, c.full))
        .collect()
}

/// 撤销放回输入框的那几句带的块（「输入框」第 7 条）：附件引用核心存着的那一份（还没配上的照本机原来的文件，两样都没有的
/// 不放，块上的字照字留着），粘贴块、文件块照原文。
pub(super) fn returned(chips: Vec<Chip>) -> Vec<crate::input::Piece> {
    chips
        .into_iter()
        .filter_map(|c| {
            let attachment = match c.kind.clone() {
                Some(kind) => Some(match (c.kept.clone(), c.file.clone()) {
                    (Some(kept), file) => crate::input::Attachment {
                        file: file.unwrap_or_default(),
                        kind,
                        kept: Some(kept),
                    },
                    (None, Some(file)) => crate::input::Attachment::local(file, kind),
                    (None, None) => return None,
                }),
                None => None,
            };
            let path = c.file.filter(|_| attachment.is_none());
            Some(crate::input::Piece {
                label: c.label,
                full: c.full,
                path,
                attachment,
            })
        })
        .collect()
}

impl App {
    /// 粘贴进来的字（终端送来的、`Ctrl+V` 读剪贴板的）：历史列表开着的进「历史：」，抽屉开着的进抽屉里写的字，
    /// 别的进输入框（大段的收成一块，`tui.md`「输入框」第 11 条）。
    pub(super) fn paste(&mut self, text: &str) {
        // 新会话开头选人格、预设时框换掉了输入框：粘贴哪都不进，选了才能打字（「新会话：人格、工作区」第 1c 条，2026-11-02
        // 项目主人改）。
        if self.seen().start_pick().is_some() {
            return;
        }
        if self.typing.history.open {
            self.typing
                .history
                .type_text(&text.replace(['\r', '\n'], " "));
        } else if self.talk.drawers.open() {
            self.drawer_paste(text);
        } else {
            self.typing.input.paste(text);
        }
    }

    /// 终端送来的一次粘贴（括起来的）：进输入框的先看是不是 macOS「终端」里 Command+V 贴的「访达」复制的文件（送进来的只有
    /// 名字，`clipboard/finder.rs`），是的照 `Ctrl+V` 收成块；别的照 [`App::paste`]。
    pub(super) fn terminal_paste(&mut self, text: &str) {
        let into_input = self.seen().start_pick().is_none()
            && !self.typing.history.open
            && !self.talk.drawers.open();
        if into_input
            && clipboard::pasted_files(text)
                .is_some_and(|files| self.typing.input.paste_files(&files))
        {
            return;
        }
        self.paste(text);
    }

    /// `Ctrl+V`（输入框、没开列表和抽屉时）：复制的是文件的收成块（图片是附件），剪贴板里有图的收成一块附件，读来的字
    /// 全是本机现成的文件的也收成块；别的照字粘贴（`tui.md`「输入框」第 12 条，2026-10-10 项目主人：「ctrl+shift+V
    /// 粘贴文字，ctrl+V 粘贴占位符」）。读不到、是空的，提示一句（「按键」）。
    pub(super) fn paste_clipboard(&mut self) {
        // 新会话开头选人格、预设：同 `paste`，哪都不进。
        if self.seen().start_pick().is_some() {
            return;
        }
        let into_input = !self.typing.history.open && !self.talk.drawers.open();
        if into_input {
            if clipboard::read_files().is_some_and(|files| self.typing.input.paste_files(&files)) {
                return;
            }
            let dir = self.typing.staging.as_ref().map(clipboard::Staging::dir);
            match dir.map_or(clipboard::Picture::Absent, clipboard::take_image) {
                clipboard::Picture::Saved(file) => {
                    self.typing.input.attach(file, IMAGE);
                    return;
                }
                // 说有图却读不出来：照实说，不去读字（读出来是图的字节，只会提示「无法读取剪贴板」）。
                clipboard::Picture::Failed => {
                    let hint = self.config.text.clipboard_image_failed.clone();
                    self.hint(hint, false);
                    return;
                }
                clipboard::Picture::Absent => {}
            }
        }
        // 抽屉开着：复制的图片文件、截图收成这一道（确认是「不允许」）的图（核心 Q-A，`drawer_attach.rs`）。
        if self.talk.drawers.open() && self.drawer_attach() {
            return;
        }
        match clipboard::read() {
            Ok(text) if text.is_empty() => {
                self.hint(self.config.text.clipboard_empty.clone(), false);
            }
            Ok(text) if into_input && self.typing.input.paste_files(&text) => {}
            Ok(text) => self.paste(&text),
            // 抽屉、历史搜索里读不成字的多半是剪贴板里放着图片：这里只收字。
            Err(_) if !into_input => self.hint(self.config.text.clipboard_text_only.clone(), false),
            Err(_) => self.hint(self.config.text.clipboard_unreadable.clone(), false),
        }
    }

    /// 配置页、首次引导里按的 `Ctrl+V`（`Alt+V` 同）：只收字，交回读到的字；读不到、是空的交回要提示的那一句（2026-11-28
    /// lite2 转来，LiteMiyu PA-1：原来这两处只收终端括起来的粘贴，Linux 上多数终端里 `Ctrl+V` 不是终端自己的粘贴键，
    /// 配置供应商密钥那一步粘不进去）。
    pub(super) fn clipboard_words(&self) -> Result<String, String> {
        let texts = &self.config.text;
        match clipboard::read() {
            Ok(text) if text.is_empty() => Err(texts.clipboard_empty.clone()),
            Ok(text) => Ok(text),
            Err(_) => Err(texts.clipboard_unreadable.clone()),
        }
    }

    /// 输入框里的附件照正文里这一种已有几个接着编号（每一帧画之前，「输入框」第 12 条）。
    pub(super) fn renumber_attachments(&mut self) {
        self.typing
            .input
            .renumber(self.talk.transcript.attachment_counts());
    }

    pub(super) fn copy(&mut self, text: &str) {
        let words = &self.config.text;
        let (message, good) = match clipboard::copy(text) {
            Ok(()) => (
                words
                    .copied
                    .replace("{count}", &text.chars().count().to_string()),
                true,
            ),
            Err(e) => (words.copy_failed.replace("{reason}", &e.to_string()), false),
        };
        self.hint(message, good);
    }
}
