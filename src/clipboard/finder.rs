//! macOS 上 Command+V 粘贴「访达」里复制的文件（蓝图 `tui.md`「输入框」第 12 条「从哪来」，2026-12-02 主人在 Mac 上报）：
//! Command+V 是「终端」自己的粘贴，只送进来括起来的一段字；复制的是文件时，送进来的只是文件名。这里在 macOS 上收到粘贴时
//! 看一眼剪贴板（照 `Ctrl+V` 读复制的文件那一路，卡住的放弃），是文件、送进来的正好是这几个文件的名字的，交回那几个文件，
//! 由输入框照 `Ctrl+V` 那样收成块；别的照旧当字。只有图、没有字的（截图）「终端」什么都不送，界面收不到，贴图照旧用 `Ctrl+V`。
//!
//! 先看送进来的字像不像文件名（不长、不带 `/`）才去读剪贴板：平常粘一段代码、一个网址不多起一个 `osascript`。

/// 送进来的字最长这么多字节还当得了一串文件名（再长的不去读剪贴板）。
const MOST: usize = 4096;

/// 终端送来的一次粘贴 `text`：在 macOS 上、剪贴板里是复制的文件、`text` 正好是它们的名字的，交回那几个文件（一行一个
/// 路径，交给 `InputBox::paste_files`）；别的交回 `None`，照旧当字。
pub fn pasted_files(text: &str) -> Option<String> {
    pasted_files_with(text, cfg!(target_os = "macos"), super::read_files)
}

/// 同 [`pasted_files`]：`mac` 说是不是 macOS，`read` 读剪贴板里复制的文件（测试里换成假的）。
pub fn pasted_files_with(
    text: &str,
    mac: bool,
    read: impl FnOnce() -> Option<String>,
) -> Option<String> {
    if !mac || !names_like(text) {
        return None;
    }
    let files = read()?;
    named(text, &files).then_some(files)
}

/// 像一串文件名：有字、不太长、不带 `/`（文件名里不会有）。
fn names_like(text: &str) -> bool {
    let text = text.trim();
    !text.is_empty() && text.len() <= MOST && !text.contains('/')
}

/// `text` 正好是 `files`（一行一个路径）这几个文件的名字，照先后、用空白隔开（「终端」送进来的样子）。
fn named(text: &str, files: &str) -> bool {
    let mut rest = text.trim();
    let mut any = false;
    for path in files.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let name = std::path::Path::new(path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(path);
        let Some(after) = rest.trim_start().strip_prefix(name) else {
            return false;
        };
        rest = after;
        any = true;
    }
    any && rest.trim().is_empty()
}

#[cfg(test)]
mod tests {
    use super::pasted_files_with;

    #[test]
    fn only_the_names_of_the_copied_files_on_a_mac_become_files() {
        let copied = || Some("/Users/alice/图/晚霞.png\n/Users/alice/报告 1.pdf".to_string());
        let got = pasted_files_with("晚霞.png\n报告 1.pdf", true, copied);
        assert_eq!(got, copied(), "送进来的正是这两个名字");
        assert_eq!(
            pasted_files_with("晚霞.png 报告 1.pdf\n", true, copied),
            copied(),
            "空格隔开、末尾带换行的也认"
        );
        assert_eq!(
            pasted_files_with("晚霞.png", true, copied),
            None,
            "少了一个：不是这次复制的"
        );
        assert_eq!(pasted_files_with("看看这个", true, copied), None, "别的字");
        assert_eq!(
            pasted_files_with("晚霞.png\n报告 1.pdf", false, copied),
            None,
            "不是 macOS"
        );
    }

    #[test]
    fn text_that_cannot_be_file_names_does_not_read_the_clipboard() {
        let never = || -> Option<String> { panic!("不该去读剪贴板") };
        assert_eq!(
            pasted_files_with("https://example.com/a", true, never),
            None
        );
        assert_eq!(pasted_files_with("  \n", true, never), None);
        assert_eq!(pasted_files_with(&"字".repeat(2000), true, never), None);
        assert_eq!(pasted_files_with("晚霞.png", false, never), None);
        assert_eq!(
            pasted_files_with("晚霞.png", true, || None),
            None,
            "剪贴板里不是文件"
        );
    }
}
