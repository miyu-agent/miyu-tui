//! 照原文数元素套了几层（往大里估），不读成树：roxmltree 读的时候照层数递归（`parse_element` 和 `parse_content` 互相调），
//! 2 MiB 的栈上套几千层就溢出，所以得在交给它以前数（2026-11-28 审计第三批 MT-43）。
//! 跳过注释、`CDATA`、处理指令；标签里引号中间的 `>`、`/>` 不算。DTD 里实体的值能带元素、引用时展开，引用最多套 10 层
//! （roxmltree 的上限）：照 DTD 里最深的那段乘 11 加上去。

/// 原文里元素最深套了几层（往大里估）。
pub fn scan(text: &str) -> usize {
    let (most, dtd) = count(text.as_bytes(), true);
    most.saturating_add(dtd.saturating_mul(11))
}

/// 数一段字：交回元素最深套了几层，和 DTD 里引号中间的值最深套了几层（`dtd` 为假时不进 DTD，照一个标签跳过）。
fn count(b: &[u8], dtd: bool) -> (usize, usize) {
    let (mut i, mut now, mut most, mut values) = (0, 0usize, 0usize, 0usize);
    while let Some(at) = b[i..].iter().position(|&c| c == b'<') {
        i += at;
        let rest = &b[i..];
        i = if rest.starts_with(b"<!--") {
            past(b, i + 4, b"-->")
        } else if rest.starts_with(b"<![CDATA[") {
            past(b, i + 9, b"]]>")
        } else if rest.starts_with(b"<?") {
            past(b, i + 2, b"?>")
        } else if rest.starts_with(b"<!") {
            let (end, deep) = declaration(b, i + 2, dtd);
            values = values.max(deep);
            end
        } else if rest.starts_with(b"</") {
            now = now.saturating_sub(1);
            tag(b, i + 2).0
        } else {
            let (end, empty) = tag(b, i + 1);
            most = most.max(now + 1);
            if !empty {
                now += 1;
            }
            end
        };
    }
    (most, values)
}

/// `from` 起找到 `end`，交回它后面的位置；找不到的到结尾。
fn past(b: &[u8], from: usize, end: &[u8]) -> usize {
    b.get(from..)
        .and_then(|rest| rest.windows(end.len()).position(|w| w == end))
        .map_or(b.len(), |at| from + at + end.len())
}

/// 一个标签从 `from` 起到 `>` 为止（引号中间的不算）：交回 `>` 后面的位置，和是不是 `/>` 收尾的空元素。
fn tag(b: &[u8], from: usize) -> (usize, bool) {
    let (mut quote, mut last) = (None, 0u8);
    for (at, &c) in b.iter().enumerate().skip(from) {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if c == b'"' || c == b'\'' => quote = Some(c),
            None if c == b'>' => return (at + 1, last == b'/'),
            None if !c.is_ascii_whitespace() => last = c,
            None => {}
        }
    }
    (b.len(), false)
}

/// `<!DOCTYPE …>`、`<!ENTITY …>` 这类声明从 `from` 起到收尾的 `>`（方括号里的内部子集、引号中间的不算）：交回 `>` 后面的
/// 位置，和引号中间的值里元素最深套了几层（`dtd` 为假时不数）。
fn declaration(b: &[u8], from: usize, dtd: bool) -> (usize, usize) {
    let (mut at, mut brackets, mut deep) = (from, 0usize, 0usize);
    while let Some(&c) = b.get(at) {
        match c {
            b'"' | b'\'' => {
                let end = b[at + 1..]
                    .iter()
                    .position(|&d| d == c)
                    .map_or(b.len(), |n| at + 1 + n);
                if dtd {
                    deep = deep.max(count(&b[at + 1..end], false).0);
                }
                at = end + 1;
                continue;
            }
            b'<' if b[at..].starts_with(b"<!--") => {
                at = past(b, at + 4, b"-->");
                continue;
            }
            b'[' => brackets += 1,
            b']' => brackets = brackets.saturating_sub(1),
            b'>' if brackets == 0 => return (at + 1, deep),
            _ => {}
        }
        at += 1;
    }
    (b.len(), deep)
}
