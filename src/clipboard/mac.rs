//! macOS 剪贴板里复制的文件（「访达」里复制的）：`osascript` 跑一段 JavaScript（JXA），问 `NSPasteboard` 要文件的网址，
//! 交回路径一行一个。AppleScript 的 `the clipboard as «class furl»` 只拿得到第一个，复制了几个的会丢。

use super::read::{run_bytes, wait};

/// 问剪贴板要复制的文件：一行一个路径，没有的印空的。
const FILES: &str = "ObjC.import('AppKit');\
var urls = $.NSPasteboard.generalPasteboard.readObjectsForClassesOptions($([$.NSURL]), $({}));\
var out = [];\
for (var i = 0; i < urls.count; i++) {\
var url = urls.objectAtIndex(i);\
if (url.isFileURL) out.push(url.path.js);\
}\
out.join('\\n')";

/// 剪贴板里是复制的文件：交回路径，一行一个；不是的、读不到的、卡住的交回 `None`。
pub fn files() -> Option<String> {
    let out = run_bytes("osascript", &["-l", "JavaScript", "-e", FILES], wait())?;
    lines(&String::from_utf8_lossy(&out))
}

/// `osascript` 印出来的：去掉末尾的换行，空的是 `None`。
fn lines(out: &str) -> Option<String> {
    let text = out.trim_matches(['\n', '\r']);
    (!text.trim().is_empty()).then(|| text.to_string())
}

#[cfg(test)]
mod tests {
    use super::{FILES, lines};

    #[test]
    fn the_printed_paths_are_kept_line_by_line() {
        assert_eq!(
            lines("/Users/alice/a b.png\n/Users/alice/c.txt\n").as_deref(),
            Some("/Users/alice/a b.png\n/Users/alice/c.txt")
        );
        assert_eq!(lines("\n"), None, "复制的不是文件");
        assert_eq!(lines(""), None);
    }

    #[test]
    fn the_script_asks_for_file_urls_and_joins_paths_by_line() {
        // 拼接时语句之间不能丢分号、换行转义要留给 JavaScript（`\n` 写在它的字符串里）。
        assert!(FILES.contains("readObjectsForClassesOptions($([$.NSURL]), $({}));var out"));
        assert!(FILES.ends_with("out.join('\\n')"));
        assert!(FILES.contains("if (url.isFileURL) out.push(url.path.js);}"));
    }
}
