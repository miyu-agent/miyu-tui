use unicode_width::UnicodeWidthStr;

use super::{clip, tail_marked, tail_words, wrap};

/// `⚠️` 是两个字符、一个字素簇，两列宽。
const WARN: &str = "⚠️";

#[test]
fn clipping_counts_a_warning_sign_as_two_columns() {
    let text = format!("{WARN}{WARN}{WARN}abc");
    let cut = clip(&text, 5);
    assert_eq!(cut, format!("{WARN}{WARN}…"));
    assert!(cut.width() <= 5);
    assert_eq!(clip("abc", 3), "abc");
}

#[test]
fn tails_keep_the_end_within_the_width() {
    let text = format!("abc{WARN}{WARN}{WARN}");
    let marked = tail_marked(&text, 5);
    assert_eq!(marked, format!("…{WARN}{WARN}"));
    assert!(marked.width() <= 5);
    assert_eq!(tail_marked("abc", 3), "abc");
}

#[test]
fn wrapping_never_splits_or_overfills_a_cluster() {
    let rows = wrap(&format!("{WARN}{WARN}{WARN}"), 4);
    assert_eq!(rows, [format!("{WARN}{WARN}"), WARN.to_string()]);
    assert_eq!(wrap("", 4), [""]);
    assert_eq!(wrap("中文", 1), ["中", "文"], "放不下一个字的也独占一行");
}

#[test]
fn a_wider_ellipsis_from_the_theme_still_fits_the_width() {
    // 蓝图「主题」第 2 条：截掉的地方照 `marks.ellipsis` 的宽度算，纯 ASCII 主题的 `...` 三格。
    let clipped = super::clip_marked("abcdefghij", 6, "...");
    assert_eq!(clipped, "abc...");
    assert_eq!(super::clip_marked("abcdefghij", 6, "…"), "abcde…");
}

#[test]
fn word_tails_drop_a_half_word_and_respect_both_limits() {
    // 截在 `what` 中间：半个词不要（同网页思考的那一小段）。
    assert_eq!(tail_words("we know what to do", 99, 10), "…to do");
    // 截在空白上：整词留着，`…` 后面不留空格。
    assert_eq!(tail_words("aaaa bbbb cccc", 99, 10), "…bbbb cccc");
    // 字数先到的照字数截（`…` 算一个）。
    assert_eq!(tail_words("aaaa bbbb cccc", 6, 99), "…cccc");
    // 只剩半个词的照留。
    assert_eq!(tail_words("abcdefghij", 99, 5), "…ghij");
    assert_eq!(tail_words("short", 160, 40), "short");
    assert!(tail_words(&format!("{WARN}{WARN}{WARN}"), 99, 5).width() <= 5);
}
