//! 排版要用的几样资料：代码怎么着色、公式怎么转写、要写的几个字。

use super::{Languages, Math};

/// Markdown 里要写的几个字（`text/zh.json` 的 `markdown`）。
#[derive(Debug, Clone)]
#[cfg_attr(test, derive(serde::Deserialize, PartialEq))]
#[cfg_attr(test, serde(deny_unknown_fields))]
pub struct Labels {
    /// 图片那一行的开头：`[图片: `。
    pub image: String,
    /// `<details>` 没写 `<summary>` 时的标题。
    pub details: String,
    /// `<details>` 标题前面的记号：收着的、展开着的（后面带一格空）。
    pub details_marks: [String; 2],
    /// 无序列表的记号：第一层、第二层、第三层起。
    pub bullets: [String; 3],
}

crate::from_json::record! { Labels, deny { image, details, details_marks, bullets } }

/// 排版要用的几样。
pub struct Kit<'a> {
    /// 代码着色照哪种语言认什么（`code.json`）。
    pub languages: &'a Languages,
    /// 行内公式的转写（`math.json`）。
    pub math: &'a Math,
    /// 要写的几个字。
    pub labels: &'a Labels,
    /// 制表位几列（`layout.json` 的 `output.tab`）：进排版以前展开（`tabs.rs`）。
    pub tab: usize,
    /// 链接后面接 ` <地址>`：shell 集成里印进终端的字归终端管，点不了标题，照原文写地址（终端自己认网址；2026-12-04 主人，
    /// W-1318 定的「shellhook 保留地址」）。终端界面只写标题，悬停看地址。
    pub addresses: bool,
}
