//! 照显示宽度截断、折行（review，2026-10-11）：一律照字素簇算列，和排版（`linebreak.rs`）、画面一样。原来几处各写一份、
//! 逐字符算，`⚠️`（U+26A0 加 FE0F）、带 ZWJ 的 emoji 算窄了：放不下的照样放、行尾被画面截掉一个字，一个字拆到两行。

use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

/// 放进 `width` 列：放不下的截掉后面、结尾写 `…`（`…` 也算在里面；记号照主题的 `marks.ellipsis`）。
pub fn clip(text: &str, width: usize) -> String {
    clip_marked(text, width, &crate::sheet::ellipsis())
}

/// 同 [`clip`]，截掉的地方写 `mark`（照它的宽度算）。
fn clip_marked(text: &str, width: usize, mark: &str) -> String {
    if text.width() <= width {
        return text.to_string();
    }
    let mark_w = mark.width();
    let mut out = String::new();
    let mut used = 0;
    for g in text.graphemes(true) {
        let w = g.width();
        if used + w + mark_w > width {
            break;
        }
        used += w;
        out.push_str(g);
    }
    out.push_str(mark);
    out
}

/// 放进 `width` 列：放不下的从前面截掉、打头写 `…`（路径的末段最有用）。
pub fn tail_marked(text: &str, width: usize) -> String {
    if text.width() <= width {
        return text.to_string();
    }
    let mark = crate::sheet::ellipsis();
    let (kept, _) = last_cols(text, width.saturating_sub(mark.width()));
    format!("{mark}{kept}")
}

/// 同 [`tail_marked`]，另外最多留 `chars` 个字（打头的 `…` 算一个），截在一个英文词中间的那半个词不要，不然开头是
/// `hat to be` 这样的半截（整截只剩半个词的照留）。思考那一行后面的那一小段用（同网页 `words.js` 的 `peek`）。
pub fn tail_words(text: &str, chars: usize, width: usize) -> String {
    if text.chars().count() <= chars && text.width() <= width {
        return text.to_string();
    }
    let mark = crate::sheet::ellipsis();
    let (room, mut left) = (width.saturating_sub(mark.width()), chars.saturating_sub(1));
    let mut from = text.len();
    let mut used = 0;
    for (i, g) in text.grapheme_indices(true).rev() {
        let (w, n) = (g.width(), g.chars().count());
        if used + w > room || n > left {
            break;
        }
        used += w;
        left -= n;
        from = i;
    }
    let raw = &text[from..];
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let half = text[..from].chars().next_back().is_some_and(word) && raw.starts_with(word);
    let rest = raw.trim_start_matches(word);
    // 截在空白上的，`…` 后面不留空格。
    let kept = if half && !rest.trim().is_empty() {
        rest.trim_start()
    } else {
        raw.trim_start()
    };
    format!("{mark}{kept}")
}

/// 照显示宽度硬折：一行放满了另起一行，一个字放不下一行的也独占一行。
pub fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut used = 0;
    for g in text.graphemes(true) {
        let w = g.width();
        if used + w > width && used > 0 {
            out.push(String::new());
            used = 0;
        }
        if let Some(last) = out.last_mut() {
            last.push_str(g);
        }
        used += w;
    }
    out
}

/// 从后往前、放得进 `width` 列的那一截，和它占几列。
fn last_cols(text: &str, width: usize) -> (String, usize) {
    let mut kept = Vec::new();
    let mut used = 0;
    for g in text.graphemes(true).rev() {
        let w = g.width();
        if used + w > width {
            break;
        }
        used += w;
        kept.push(g);
    }
    kept.reverse();
    (kept.concat(), used)
}

#[cfg(test)]
mod tests;
