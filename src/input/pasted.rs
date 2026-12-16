//! 大段粘贴收成一块（蓝图 `tui.md`「输入框」第 11 条）：什么时候收、块上写什么，和一段带着块的字（[`Draft`]）。
//!
//! 块在输入框的字里就是它上面写的那几个字（`[已粘贴 14 行]`）。块在哪、原文是什么按位置记着，编辑时跟着挪，
//! 不靠认字：两块写出来一样也各是各的原文，自己打出一样的字不算一块。

use std::sync::Arc;

use super::attach::Attachment;

/// 什么时候收成一块、块上写什么（`layout.json`、`text/zh.json`）。
#[derive(Debug, Clone)]
pub struct PasteRule {
    /// 超过这么多行收。
    pub lines: usize,
    /// 超过这么多字收。
    pub chars: usize,
    /// 块上写的：`{lines}` 行数。
    pub label: String,
}

impl PasteRule {
    /// 从不收：还没照配置设好时用。
    pub fn never() -> Self {
        Self {
            lines: usize::MAX,
            chars: usize::MAX,
            label: String::new(),
        }
    }

    /// 这一段要不要收成一块：超过行数或者超过字数。
    pub fn folds(&self, text: &str) -> bool {
        line_count(text) > self.lines || text.chars().count() > self.chars
    }

    /// 这一段收成的块上写的字。
    pub fn label(&self, text: &str) -> String {
        self.label.replace("{lines}", &line_count(text).to_string())
    }
}

/// 几行：末尾的换行不算多出一行。
fn line_count(text: &str) -> usize {
    text.trim_end_matches('\n').split('\n').count()
}

/// 字里的一块：占 `[start, end)` 这几个字节（写的是块上的字），原文是 `text`。附件的 `text` 就是块上的字：发出去时
/// 字里照留 `[图片 1]`（蓝图「输入框」第 12 条）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    /// 从第几个字节起。
    pub start: usize,
    /// 到第几个字节（不含）。
    pub end: usize,
    /// 粘贴的原文：输入框、输入历史、正文里的块、退回的草稿共用这一份（蓝图「量尺」大段粘贴：原来各拷一份，粘 600 kB 常驻
    /// 四份）。
    pub text: Arc<str>,
    /// 附件：本机的哪个文件、哪一种。粘贴块是 `None`。
    pub attachment: Option<Attachment>,
    /// 文件块：拖进来的别的文件、目录，`text` 是写进话里的路径（蓝图「输入框」第 12 条）。别的块是 `None`。
    pub path: Option<std::path::PathBuf>,
}

impl Block {
    /// 点名技能的那一块（`Editor::insert_skill`）：块上的字和原文一样、`$` 打头，不是附件也不是文件。发出去的话在正文里照字写
    /// （`$名字` 强调色），不当粘贴块画。
    pub fn is_skill(&self, label: &str) -> bool {
        self.attachment.is_none()
            && self.path.is_none()
            && label.starts_with('$')
            && *self.text == *label
    }

    /// 点这一块打开哪个文件：附件的文件、文件块的路径；粘贴块、没有本机位置的附件（剪贴板贴的、核心存着的）是 `None`。
    pub fn opens(&self) -> Option<&std::path::Path> {
        if let Some(attached) = &self.attachment {
            return attached.has_file().then_some(attached.file.as_path());
        }
        self.path.as_deref()
    }
}

/// 发过的一句：连同粘贴块，和发出去的时刻（输入历史列表写「几分钟前」，蓝图「输入历史列表」第 1 条）。
#[derive(Debug, Clone)]
pub struct Sent {
    /// 发的字和粘贴块。
    pub draft: Draft,
    /// 什么时候发的：墙上的钟（记进文件、重启以后还要算「几天前」）。
    pub at: std::time::SystemTime,
}

/// 一段带着块的字：输入框里的样子，和每一块在哪、原文是什么。输入历史、暂存、发出去都用它。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Draft {
    /// 输入框里的样子。
    pub text: String,
    /// 每一块，从前往后，不叠着。
    pub blocks: Vec<Block>,
}

impl Draft {
    /// 没有块的一段字。
    pub fn plain(text: &str) -> Self {
        Self {
            text: text.to_string(),
            blocks: Vec::new(),
        }
    }

    /// 照正文里记着的样子和原文拼回来（被退回的排队消息）：每一块照先后在字里往后找它的样子。
    pub fn from_pasted(text: &str, pasted: &[(String, Arc<str>)]) -> Self {
        let mut blocks = Vec::new();
        let mut from = 0;
        for (label, full) in pasted {
            if let Some(at) = text[from..].find(label.as_str()) {
                let start = from + at;
                blocks.push(Block {
                    start,
                    end: start + label.len(),
                    text: full.clone(),
                    attachment: None,
                    path: None,
                });
                from = start + label.len();
            }
        }
        Self {
            text: text.to_string(),
            blocks,
        }
    }

    /// 撤销放回的一句照核心给的全文拼回块（输入历史里找不到这句时，蓝图「输入框」第 7 条）：`pieces` 是撤掉的那几句正文里
    /// 记着的块，照先后在全文里往后找。粘贴块、文件块发出去换成了原文，照原文找、收回成块；附件发出去字里写着块上的字，照块上的
    /// 字找，没写的（网页发的）接在最后。找不到的粘贴块、文件块照全文留着。
    pub fn from_said(said: &str, pieces: &[Piece]) -> Self {
        let mut text = String::with_capacity(said.len());
        let mut blocks = Vec::new();
        let mut rest = said;
        let mut tail = Vec::new();
        for piece in pieces {
            let needle = match piece.attachment {
                Some(_) => piece.label.as_str(),
                None => &*piece.full,
            };
            match rest.find(needle).filter(|_| !needle.is_empty()) {
                Some(at) => {
                    text.push_str(&rest[..at]);
                    blocks.push(piece.block(&mut text));
                    rest = &rest[at + needle.len()..];
                }
                None if piece.attachment.is_some() => tail.push(piece),
                None => {}
            }
        }
        text.push_str(rest);
        for piece in tail {
            if !text.is_empty() && !text.ends_with(char::is_whitespace) {
                text.push(' ');
            }
            blocks.push(piece.block(&mut text));
        }
        Self { text, blocks }
    }

    /// 在编辑器里改过的字（`text`）照原来那一份（`before`）把块接回去：每一块照先后在新的字里往后找它原来的样子，
    /// 找到的留着、挪到新的位置，删掉了的块不要（蓝图「按键」`Ctrl+G`）。
    pub fn rebind(text: &str, before: &Draft) -> Self {
        let mut blocks = Vec::new();
        let mut from = 0;
        for block in &before.blocks {
            let label = &before.text[block.start..block.end];
            if let Some(at) = text[from..].find(label) {
                let start = from + at;
                blocks.push(Block {
                    start,
                    end: start + label.len(),
                    ..block.clone()
                });
                from = start + label.len();
            }
        }
        Self {
            text: text.to_string(),
            blocks,
        }
    }

    /// 发出去的全文：每一块换回原文。
    pub fn expand(&self) -> String {
        self.expand_range(0, self.text.len())
    }

    /// `[start, end)` 这一截的全文（复制选中的字）：整个落在里面的块换回原文。
    pub fn expand_range(&self, start: usize, end: usize) -> String {
        let mut out = String::with_capacity(end - start);
        let mut at = start;
        for b in self
            .blocks
            .iter()
            .filter(|b| b.start >= start && b.end <= end)
        {
            out.push_str(&self.text[at..b.start]);
            out.push_str(&b.text);
            at = b.end;
        }
        out.push_str(&self.text[at..end]);
        out
    }

    /// 附件：照先后，每一个发出去的那一项（本机的文件先 `blob.put`，蓝图「输入框」第 12 条；核心存着的直接引用，第 7 条）。
    pub fn attachments(&self) -> Vec<crate::core::Outgoing> {
        self.blocks
            .iter()
            .filter_map(|b| b.attachment.as_ref().map(super::Attachment::outgoing))
            .collect()
    }

    /// 收不了的附件改成文件块：发出去写路径、不当附件（「输入框」第 12 条「照模型收」）。交回改了的那几种。
    pub fn demote(&mut self, refused: &[String]) -> Vec<String> {
        let mut kinds: Vec<String> = Vec::new();
        for block in &mut self.blocks {
            // 没有本机位置的（剪贴板贴的、核心存着的）写不成路径：照旧当附件发
            let refuses = |a: &mut super::Attachment| refused.contains(&a.kind) && a.has_file();
            let Some(attached) = block.attachment.take_if(refuses) else {
                continue;
            };
            block.text = super::dropped::quoted(&attached.file).into();
            block.path = Some(attached.file);
            if !kinds.contains(&attached.kind) {
                kinds.push(attached.kind);
            }
        }
        kinds
    }

    /// 接上另一段，中间隔 `sep`（几条被退回的消息拼成一段）。
    pub fn append(&mut self, other: Draft, sep: &str) {
        if !self.text.is_empty() {
            self.text.push_str(sep);
        }
        let shift = self.text.len();
        self.text.push_str(&other.text);
        self.blocks.extend(other.blocks.into_iter().map(|b| Block {
            start: b.start + shift,
            end: b.end + shift,
            ..b
        }));
    }
}

/// 撤销放回的一句里的一块（[`Draft::from_said`]）：块上的字、原文，文件块的路径、附件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    /// 块上的字：`[已粘贴 14 行]`、`[图片 1]`。
    pub label: String,
    /// 原文：粘贴的字、文件块的路径；附件的是块上的字。
    pub full: Arc<str>,
    /// 文件块：写进话里的路径。
    pub path: Option<std::path::PathBuf>,
    /// 附件。
    pub attachment: Option<Attachment>,
}

impl Piece {
    /// 块上的字接在 `text` 后面，交回这一块。
    fn block(&self, text: &mut String) -> Block {
        let start = text.len();
        text.push_str(&self.label);
        Block {
            start,
            end: text.len(),
            text: match self.attachment {
                Some(_) => self.label.as_str().into(),
                None => self.full.clone(),
            },
            attachment: self.attachment.clone(),
            path: self.path.clone(),
        }
    }
}

impl From<&str> for Draft {
    fn from(text: &str) -> Self {
        Self::plain(text)
    }
}
