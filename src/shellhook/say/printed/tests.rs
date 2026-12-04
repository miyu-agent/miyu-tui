//! OSC 8 的开头：认哪些地址、怎么编码。

use super::{CLOSE, open};

#[test]
fn web_and_file_addresses_open_and_others_do_not() {
    assert_eq!(
        open("https://example.com/a?b=1").as_deref(),
        Some("\u{1b}]8;;https://example.com/a?b=1\u{1b}\\")
    );
    assert!(open("HTTP://example.com").is_some(), "协议名不分大小写");
    assert!(open("file:///tmp/a.png").is_some());
    for other in [
        "/tmp/a.png",
        "mailto:a@b.c",
        "javascript:alert(1)",
        "miyu://x",
    ] {
        assert_eq!(open(other), None, "{other}");
    }
    assert_eq!(CLOSE, "\u{1b}]8;;\u{1b}\\");
}

#[test]
fn control_bytes_spaces_and_wide_text_are_escaped() {
    let got = open("https://example.com/\u{1b}]8;;evil\u{7} 中").unwrap();
    assert_eq!(
        got,
        "\u{1b}]8;;https://example.com/%1B]8;;evil%07%20%E4%B8%AD\u{1b}\\"
    );
    // 开头那段之外没有别的 ESC、BEL：地址断不开序列。
    let inner = &got[2..got.len() - 2];
    assert!(!inner.contains('\u{1b}') && !inner.contains('\u{7}'));
}

#[test]
fn addresses_too_long_are_left_as_text() {
    let long = format!("https://example.com/{}", "a".repeat(2100));
    assert_eq!(open(&long), None);
}
