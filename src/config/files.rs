//! 「文件修改」的字（`text/zh.json` 的 `files`；蓝图 `tui.md`「文件修改」，发版前 check 9）。

/// 「文件修改」的字。
#[derive(Debug, Clone)]
#[cfg_attr(test, derive(serde::Deserialize, PartialEq))]
#[cfg_attr(test, serde(deny_unknown_fields))]
pub struct FilesTexts {
    /// 侧边栏那一块的小标题、那一页上边框的标题。
    pub title: String,
    /// 那一页上边框标题后面：`{n}` 几个文件。
    pub count: String,
    /// 侧边栏放不下的：`{n}` 还有几个。
    pub more: String,
    /// `/files` 时这个会话还没改过文件。
    pub none: String,
    /// 那一页下面的按键提示：一条一个 `[键, 做什么]`，最后一条是 `Esc`。
    pub hints: Vec<[String; 2]>,
    /// 对选中的文件做的两个键（打开、所在文件夹）：接在 `Esc` 前面，删到了回收站的不写。
    pub file_hints: Vec<[String; 2]>,
    /// 要打开、选中的文件不在了：`{path}` 完整的路径。
    pub missing: String,
    /// 打开就会运行的没开，改成在文件夹里选中了。
    pub selected: String,
}

crate::from_json::record! { FilesTexts, deny { title, count, more, none, hints, file_hints, missing, selected } }
