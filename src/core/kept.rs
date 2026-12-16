//! 核心已经存着的附件（蓝图 `tui.md`「输入框」第 7 条，`protocol.md` 的 `session.send` 的 `attachments`）：撤销放回输入框的那句
//! 带的图片、文件照正文里那几句记着的放回来，再发时直接引用核心存好的那一份，不重传，也不靠本机的文件还在不在
//! （2026-12-17：原来只认输入历史，网页发的、一次撤几句的，图丢了只剩块上的字）。

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::Attached;

/// 一件核心存着的附件：`session.send` 的 `attachments` 里的一项照它写。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    /// 存好的那一份；只给了路径的（核心 AT-1）没有。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blob: Option<String>,
    /// 文件名。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// 媒体类型。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media_type: Option<String>,
    /// 原来在本机的哪儿：剪贴板贴的没有。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

impl Kept {
    /// 正文里那一句附的：有 `blob` 的，或者只给了路径的；两样都没有的（拼不出一项）是 `None`。
    pub fn of(attached: &Attached) -> Option<Self> {
        let usable = attached.blob.is_some() || (attached.path_only && attached.path.is_some());
        usable.then(|| Self {
            blob: attached.blob.clone(),
            name: attached.name.clone(),
            media_type: (!attached.media_type.is_empty()).then(|| attached.media_type.clone()),
            path: attached.path.clone(),
        })
    }

    /// `attachments` 里的一项：有 `blob` 的写 `blob`、`name`、`media_type`、`path`，只给了路径的写 `path`、`name`。
    pub fn item(&self) -> Value {
        let mut item = match &self.blob {
            Some(blob) => json!({"blob": blob}),
            None => json!({}),
        };
        let name = self.name.clone().or_else(|| {
            let path = self.path.as_deref()?;
            let name = std::path::Path::new(path).file_name()?;
            Some(name.to_string_lossy().into_owned())
        });
        for (key, value) in [
            ("name", name),
            (
                "media_type",
                self.media_type.clone().filter(|_| self.blob.is_some()),
            ),
            ("path", self.path.clone()),
        ] {
            if let Some(value) = value {
                item[key] = json!(value);
            }
        }
        item
    }
}

/// 一句话带的一件附件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outgoing {
    /// 本机的文件：发之前先 `blob.put`。
    File(PathBuf),
    /// 核心存着的：直接引用。
    Kept(Kept),
}

/// 是这个本机文件（测试、比较换没换附件时照文件比）。
impl PartialEq<PathBuf> for Outgoing {
    fn eq(&self, other: &PathBuf) -> bool {
        matches!(self, Self::File(file) if file == other)
    }
}

impl From<PathBuf> for Outgoing {
    fn from(file: PathBuf) -> Self {
        Self::File(file)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{Attached, Kept};

    #[test]
    fn a_stored_attachment_becomes_an_item_that_names_its_blob() {
        let image = Attached {
            media_type: "image/png".into(),
            name: Some("晚霞.png".into()),
            path: Some("/home/me/晚霞.png".into()),
            path_only: false,
            blob: Some("sha256:aa".into()),
        };
        let kept = Kept::of(&image).unwrap();
        assert_eq!(
            kept.item(),
            json!({"blob": "sha256:aa", "name": "晚霞.png", "media_type": "image/png", "path": "/home/me/晚霞.png"})
        );
        let big = Attached {
            media_type: String::new(),
            name: None,
            path: Some("/home/me/旅行.mp4".into()),
            path_only: true,
            blob: None,
        };
        assert_eq!(
            Kept::of(&big).unwrap().item(),
            json!({"name": "旅行.mp4", "path": "/home/me/旅行.mp4"}),
            "只给了路径的照只给路径的一项写"
        );
        let lost = Attached {
            blob: None,
            ..image
        };
        assert_eq!(
            Kept::of(&lost),
            None,
            "没有 blob 也不是只给路径的：拼不出一项"
        );
    }
}
