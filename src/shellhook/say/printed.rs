//! 印进 shell 的一行和它上面的链接（图纸 `shellhook.md`「怎么印」第 3e 条）：印进终端的字归终端管，Miyu 管不到鼠标，链接照
//! OSC 8 写进去，终端自己让它能点（2026-12-04 主人：shell 里的标题点不了）。不认 OSC 8 的终端照样只见字。

use ratatui::text::Line;

use crate::ui::rows::Row;

/// 一个链接：起列、止列（不含，从行首算）、地址。
pub type Link = (u16, u16, String);

/// 印的一行：画出来的样子，和这一行上的链接。
#[derive(Debug, Clone, Default)]
pub struct Printed {
    pub line: Line<'static>,
    pub links: Vec<Link>,
}

impl From<Line<'static>> for Printed {
    fn from(line: Line<'static>) -> Self {
        Self {
            line,
            links: Vec::new(),
        }
    }
}

impl Printed {
    /// 排好的一行：链接的列从内容开头算，换成从行首算。
    pub fn of(row: Row) -> Self {
        let x = row.content_x;
        let links = row
            .links()
            .iter()
            .map(|(from, to, url)| (x + from, x + to, url.clone()))
            .collect();
        Self {
            line: row.line,
            links,
        }
    }
}

/// 地址最长多少字节（编码以后）：再长的不包，照字印。VTE 的上限，kitty、WezTerm 都比它宽。
const LONGEST: usize = 2083;

/// 收尾：后面的字不再是链接。
pub const CLOSE: &str = "\u{1b}]8;;\u{1b}\\";

/// 链接开头：只认 `http`、`https`、`file`（别的点了终端也不知道怎么开，本机路径在远处的 shell 里会开错机器）。照 OSC 8
/// 的写法地址里只留 `!` 到 `~`，别的字节（控制字符、ESC、BEL、空格、中文）写成 `%XX`，写进终端的序列断不开。太长的不包。
pub fn open(url: &str) -> Option<String> {
    let scheme = url.split_once("://")?.0.to_ascii_lowercase();
    if !matches!(scheme.as_str(), "http" | "https" | "file") {
        return None;
    }
    let mut uri = String::with_capacity(url.len());
    for byte in url.bytes() {
        if (0x21..=0x7e).contains(&byte) {
            uri.push(char::from(byte));
        } else {
            uri.push_str(&format!("%{byte:02X}"));
        }
    }
    (uri.len() <= LONGEST).then(|| format!("\u{1b}]8;;{uri}\u{1b}\\"))
}

#[cfg(test)]
mod tests;
