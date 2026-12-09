//! 流式时只重排最后一块（W-1317，2026-12-03 项目主人定做；core1 转的 CPU 研究：原来每帧把正在收的整篇回答从头解析、
//! 折行，24 KB 的回答每帧 1.1 → 3.4 ms，跟着回答的长度涨）：找一个切口，切口前面那一截排好记着（`md_cache.rs`），
//! 每帧只排后面那一截。切口的条件是两截分开排、中间空一行，和整篇一起排一模一样（`stream_tests.rs` 拿整篇和每个前缀
//! 逐行比着守）。拿不准的写法（脚注、引用式链接的定义、HTML 块、块级公式）整篇照旧，不找切口。

use super::{Folded, MdLine};

/// 两截分开排的行接起来：中间空一行（[`gap`]）。
pub fn join(mut head: Vec<MdLine>, tail: Vec<MdLine>) -> Vec<MdLine> {
    if !head.is_empty() && !tail.is_empty() {
        head.push(gap());
    }
    head.extend(tail);
    head
}

/// 两截中间的那一行空行，同整篇排时块与块之间的那一行（`layout.rs` 的 `gap`）。
pub fn gap() -> MdLine {
    MdLine {
        lead: Vec::new(),
        folded: Folded::default(),
        copy: true,
        figure: None,
        details: None,
        card: None,
    }
}

/// 能切的地方（字节位置，从小到大），每帧切在最后一个、后半截最短：在每一个切口切开，两截分开排、中间空一行接上，都和整篇排的一样。切口在一个空行
/// 后面：前面不在代码围栏里，后面那一行顶格写、不是列表、引用、缩进的续行（那几种会接上前面那一块）。拿不准的写法一个
/// 都没有。前半截照一个切口排好记着以后，字多了、最后一个切口往后挪了，只要原来那个还是切口，就只排两个切口中间那段
/// 接上去（`md_cache.rs` 的 `head`）。
pub fn cuts(text: &str) -> Vec<usize> {
    let mut found = Vec::new();
    if risky(text) {
        return found;
    }
    let mut fence: Option<(u8, usize)> = None;
    let mut blank_before = false;
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let start = at;
        at += line.len();
        let body = line.trim_end_matches(['\n', '\r']);
        if let Some((mark, len)) = fence {
            if closes(body, mark, len) {
                fence = None;
            }
            blank_before = false;
            continue;
        }
        if body.trim().is_empty() {
            blank_before = true;
            continue;
        }
        if blank_before && start > 0 && starts_fresh(body) {
            found.push(start);
        }
        blank_before = false;
        fence = opens(body);
    }
    found
}

/// 整篇照旧排的写法：脚注、引用式链接的定义（后面的定义会改前面的链接）、顶格的 HTML 块（`<details>` 跨好几块、
/// 照第几个记点开没有）、块级公式（`$$`、`\[` 里可以有空行）。
fn risky(text: &str) -> bool {
    text.contains("[^")
        || text.contains("$$")
        || text.contains("\\[")
        || text.lines().any(|line| {
            let line = line.trim_start_matches(' ');
            line.starts_with('<') || (line.starts_with('[') && line.contains("]:"))
        })
}

/// 顶格、开一个新块的一行：不是空白开头（缩进的续行、缩进代码），不是列表、引用（会接上前面的列表、引用）。
fn starts_fresh(line: &str) -> bool {
    let Some(first) = line.chars().next() else {
        return false;
    };
    if first.is_whitespace() || first == '>' {
        return false;
    }
    !list_marker(line)
}

/// 列表项的开头：`-`、`*`、`+` 后面跟空格或行尾，或者数字后面跟 `.`、`)` 再跟空格或行尾。
fn list_marker(line: &str) -> bool {
    let bytes = line.as_bytes();
    let after = |i: usize| bytes.get(i).is_none_or(|b| *b == b' ' || *b == b'\t');
    match bytes.first() {
        Some(b'-' | b'*' | b'+') => after(1),
        Some(b) if b.is_ascii_digit() => {
            let digits = bytes.iter().take_while(|b| b.is_ascii_digit()).count();
            matches!(bytes.get(digits), Some(b'.' | b')')) && after(digits + 1)
        }
        _ => false,
    }
}

/// 这一行开代码围栏：最多三个空格缩进，三个以上的 `` ` `` 或 `~`。
fn opens(line: &str) -> Option<(u8, usize)> {
    let indent = line.len() - line.trim_start_matches(' ').len();
    if indent > 3 {
        return None;
    }
    let rest = &line.as_bytes()[indent..];
    let mark = *rest.first()?;
    if mark != b'`' && mark != b'~' {
        return None;
    }
    let len = rest.iter().take_while(|b| **b == mark).count();
    // 反引号围栏的说明里不能再有反引号（CommonMark），那是一段行内代码。
    let info = &rest[len..];
    (len >= 3 && !(mark == b'`' && info.contains(&b'`'))).then_some((mark, len))
}

/// 这一行关上 `mark`、至少 `len` 个的围栏：最多三个空格缩进，后面只有空白。
fn closes(line: &str, mark: u8, len: usize) -> bool {
    let indent = line.len() - line.trim_start_matches(' ').len();
    if indent > 3 {
        return false;
    }
    let rest = line[indent..].trim_end();
    rest.len() >= len && rest.bytes().all(|b| b == mark)
}
