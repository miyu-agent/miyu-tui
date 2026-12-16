//! 思考那一行要的两样字（蓝图 `tui.md`「时间线」第 5 条，2026-12-15 照网页 77ce3b7b）：思考摘要的标题、收着时接在后面的
//! 那一小段（窥视）的原文。这里只认字；截多长、画在哪在 `ui/timeline/thought.rs`。
//!
//! 标题是单独成行的整行加粗 `**标题**`，前面是开头或空行（OpenAI Responses 的 reasoning summary、有的 Anthropic 中转）；
//! 句子里的加粗、还没写完的半截不算。没有加粗标题的照旧：摘要的段落不当标题（2026-12-16 主人）。

use super::{Step, StepKind};

/// 标题最多几个字（同网页 `TITLE_LINE` 的 `{1,120}`）。
const TITLE_CHARS: usize = 120;

/// 思考的字认到哪了：认过的字数（字节）、最后一个标题在哪（字节，不含 `**`）。
#[derive(Debug, Clone, Copy, Default)]
pub struct Titled {
    scanned: usize,
    title: Option<(usize, usize)>,
}

impl Step {
    /// 思考那一步现在的标题：最后一个标题行。没有的、不是思考的是 `None`。
    pub fn thought_title(&self) -> Option<&str> {
        let StepKind::Thought { text } = &self.kind else {
            return None;
        };
        self.title_line(text)
    }

    /// 收着时接在那一行后面的那一小段的原文：思考末尾 `chars` 个字的四倍那一截（够写满还富余，不每帧把全文扫一遍），去掉
    /// 标题行、末尾还没写完的半截标题、Markdown 的记号，空白压成一个空格。截多长归画的那一边。
    pub fn thought_peek(&self, chars: usize) -> String {
        let StepKind::Thought { text } = &self.kind else {
            return String::new();
        };
        let from = text
            .char_indices()
            .rev()
            .nth(chars.saturating_mul(4).saturating_sub(1))
            .map_or(0, |(i, _)| i);
        let kept = without_titles(&text[from..]);
        let plain: Vec<String> = kept.lines().map(plain_markdown).collect();
        plain
            .join(" ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// 最后一个标题行（不含 `**`、去掉首尾空白）。字只往后长：从上一次认到的最后一行的开头接着认，那一行可能还没写完
    /// （接着长成句子里的加粗），那一行里认到的标题作废重认。字变短了、对不上的从头认。
    fn title_line<'a>(&self, text: &'a str) -> Option<&'a str> {
        let mut seen = self.titled.get();
        if seen.scanned > text.len() || !text.is_char_boundary(seen.scanned) {
            seen = Titled::default();
        }
        let mut from = text[..seen.scanned].rfind('\n').map_or(0, |n| n + 1);
        // 最后一个标题就在要重认的那一行里：它前面那个没记，从头认（少见：标题行接着长成了句子）。
        if seen.title.is_some_and(|(start, _)| start >= from) {
            from = 0;
        }
        let mut title = seen.title.filter(|&(start, _)| start < from);
        let mut after_blank = from == 0 || blank(previous_line(text, from));
        let mut at = from;
        for line in text[from..].split('\n') {
            if after_blank && let Some((start, end)) = title_in(line) {
                title = Some((at + start, at + end));
            }
            after_blank = blank(line);
            at += line.len() + 1;
        }
        self.titled.set(Titled {
            scanned: text.len(),
            title,
        });
        title.map(|(start, end)| &text[start..end])
    }
}

/// 这一行是标题行的，标题在行里的哪一截（字节，去了 `**` 和首尾空白）。
fn title_in(line: &str) -> Option<(usize, usize)> {
    let lead = line.len() - line.trim_start_matches([' ', '\t']).len();
    let body = line.trim_matches([' ', '\t']);
    let inner = body.strip_prefix("**")?.strip_suffix("**")?;
    let count = inner.chars().count();
    if inner.contains(['*', '\n']) || count == 0 || count > TITLE_CHARS {
        return None;
    }
    let trimmed = inner.trim();
    if trimmed.is_empty() {
        return None;
    }
    let start = lead + 2 + (inner.len() - inner.trim_start().len());
    Some((start, start + trimmed.len()))
}

/// 只有空格、制表符的一行（同网页的 `\n[ \t]*\n`）。
fn blank(line: &str) -> bool {
    line.trim_matches([' ', '\t']).is_empty()
}

/// `at`（一行的开头）的上一行。
fn previous_line(text: &str, at: usize) -> &str {
    let before = &text[..at.saturating_sub(1)];
    &before[before.rfind('\n').map_or(0, |n| n + 1)..]
}

/// 去掉标题行和末尾还没写完的半截标题（`**Plann`），收着时那一小段用。
fn without_titles(text: &str) -> String {
    let mut kept: Vec<&str> = Vec::new();
    let mut after_blank = true;
    for line in text.split('\n') {
        if !(after_blank && title_in(line).is_some()) {
            kept.push(line);
        }
        after_blank = blank(line);
    }
    if let Some(last) = kept.last()
        && let Some(rest) = last.trim_start_matches([' ', '\t']).strip_prefix("**")
        && !rest.strip_suffix('*').unwrap_or(rest).contains('*')
    {
        kept.pop();
    }
    kept.join("\n")
}

/// 一行去掉 Markdown 的记号（同网页 `plainMarkdown`）：`[字](地址)` 只留字，行首的 `#`、`>`、列表记号，`**`、`__`、反引号。
fn plain_markdown(line: &str) -> String {
    let line = links(line);
    let rest = line.trim_start_matches([' ', '\t']);
    let rest = if line.len() - rest.len() <= 3 {
        strip_lead(rest)
    } else {
        &line
    };
    rest.replace("**", "").replace("__", "").replace('`', "")
}

/// 行首的标题 `#`、引用 `>`、列表记号（`-`、`*`、`+`、`1.`、`1)`）连同后面的空白；没有的照原样。
fn strip_lead(line: &str) -> &str {
    let hashes = line.len() - line.trim_start_matches('#').len();
    if (1..=6).contains(&hashes) {
        let rest = &line[hashes..];
        let body = rest.trim_start_matches([' ', '\t']);
        if body.len() < rest.len() {
            return body;
        }
    }
    if let Some(rest) = line.strip_prefix('>') {
        return rest.strip_prefix([' ', '\t']).unwrap_or(rest);
    }
    let digits = line.len() - line.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let marker = if digits > 0 {
        line[digits..].strip_prefix(['.', ')'])
    } else {
        line.strip_prefix(['-', '*', '+'])
    };
    if let Some(rest) = marker {
        let body = rest.trim_start_matches([' ', '\t']);
        if body.len() < rest.len() {
            return body;
        }
    }
    line
}

/// `[字](地址)`、`![字](地址)` 只留字（字、地址里没有换行；地址里没有 `)`）。
fn links(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(open) = rest.find('[') {
        let after = &rest[open + 1..];
        let linked = after.find(']').and_then(|close| {
            let target = after[close + 1..].strip_prefix('(')?;
            let end = target.find(')')?;
            Some((close, close + 1 + 1 + end + 1))
        });
        let Some((close, used)) = linked else {
            out.push_str(&rest[..=open]);
            rest = after;
            continue;
        };
        let head = &rest[..open];
        out.push_str(head.strip_suffix('!').unwrap_or(head));
        out.push_str(&after[..close]);
        rest = &after[used..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests;
