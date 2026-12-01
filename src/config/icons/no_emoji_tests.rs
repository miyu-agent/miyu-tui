//! 普通字符那一套里没有能画成 emoji 的字（蓝图 `tui.md`「图标」第 2 条，2026-12-01 主人报：Windows Terminal、PowerShell 里
//! 「已思考」前面的 `✳`、「读取」前面的 `⚙` 画成了彩色 emoji）。

use super::builtin;
use super::tests::every_icon;

/// BMP 里 `Emoji=Yes` 的字，照 Unicode 的 emoji-data.txt（13.0，2020-01-28；之后几版新加的 emoji 都不在 BMP 里）抄下、
/// 相邻的并成一段。ASCII 的 `#`、`*`、`0`–`9` 也是 `Emoji=Yes`，但只在后面接 `U+FE0F U+20E3` 成了键帽才画成 emoji，不列。
/// 默认文字呈现（`Emoji_Presentation=No`）的也列进来：终端的字体里没有这个字时退到 emoji 字体，`U+2699`、`U+2733` 就是这样。
const EMOJI_BMP: [(u32, u32); 87] = [
    (0x00A9, 0x00A9),
    (0x00AE, 0x00AE),
    (0x203C, 0x203C),
    (0x2049, 0x2049),
    (0x2122, 0x2122),
    (0x2139, 0x2139),
    (0x2194, 0x2199),
    (0x21A9, 0x21AA),
    (0x231A, 0x231B),
    (0x2328, 0x2328),
    (0x23CF, 0x23CF),
    (0x23E9, 0x23F3),
    (0x23F8, 0x23FA),
    (0x24C2, 0x24C2),
    (0x25AA, 0x25AB),
    (0x25B6, 0x25B6),
    (0x25C0, 0x25C0),
    (0x25FB, 0x25FE),
    (0x2600, 0x2604),
    (0x260E, 0x260E),
    (0x2611, 0x2611),
    (0x2614, 0x2615),
    (0x2618, 0x2618),
    (0x261D, 0x261D),
    (0x2620, 0x2620),
    (0x2622, 0x2623),
    (0x2626, 0x2626),
    (0x262A, 0x262A),
    (0x262E, 0x262F),
    (0x2638, 0x263A),
    (0x2640, 0x2640),
    (0x2642, 0x2642),
    (0x2648, 0x2653),
    (0x265F, 0x2660),
    (0x2663, 0x2663),
    (0x2665, 0x2666),
    (0x2668, 0x2668),
    (0x267B, 0x267B),
    (0x267E, 0x267F),
    (0x2692, 0x2697),
    (0x2699, 0x2699),
    (0x269B, 0x269C),
    (0x26A0, 0x26A1),
    (0x26A7, 0x26A7),
    (0x26AA, 0x26AB),
    (0x26B0, 0x26B1),
    (0x26BD, 0x26BE),
    (0x26C4, 0x26C5),
    (0x26C8, 0x26C8),
    (0x26CE, 0x26CF),
    (0x26D1, 0x26D1),
    (0x26D3, 0x26D4),
    (0x26E9, 0x26EA),
    (0x26F0, 0x26F5),
    (0x26F7, 0x26FA),
    (0x26FD, 0x26FD),
    (0x2702, 0x2702),
    (0x2705, 0x2705),
    (0x2708, 0x270D),
    (0x270F, 0x270F),
    (0x2712, 0x2712),
    (0x2714, 0x2714),
    (0x2716, 0x2716),
    (0x271D, 0x271D),
    (0x2721, 0x2721),
    (0x2728, 0x2728),
    (0x2733, 0x2734),
    (0x2744, 0x2744),
    (0x2747, 0x2747),
    (0x274C, 0x274C),
    (0x274E, 0x274E),
    (0x2753, 0x2755),
    (0x2757, 0x2757),
    (0x2763, 0x2764),
    (0x2795, 0x2797),
    (0x27A1, 0x27A1),
    (0x27B0, 0x27B0),
    (0x27BF, 0x27BF),
    (0x2934, 0x2935),
    (0x2B05, 0x2B07),
    (0x2B1B, 0x2B1C),
    (0x2B50, 0x2B50),
    (0x2B55, 0x2B55),
    (0x3030, 0x3030),
    (0x303D, 0x303D),
    (0x3297, 0x3297),
    (0x3299, 0x3299),
];

/// 这个字有没有 emoji 形：BMP 里的照 [`EMOJI_BMP`]，BMP 以外的一律当有（emoji 大多住在那里，出厂图标本来也只用 BMP）；
/// 变体选择符 `U+FE0F`（要 emoji 呈现）也算。
fn emoji(c: char) -> bool {
    let c = u32::from(c);
    c > 0xFFFF || c == 0xFE0F || EMOJI_BMP.iter().any(|&(a, b)| (a..=b).contains(&c))
}

#[test]
fn no_plain_icon_has_an_emoji_form() {
    let sets = builtin().unwrap();
    let plain = sets.iter().find(|s| s.name == "plain").unwrap();
    let mut all = every_icon(plain);
    all.extend([
        plain.pin.as_str(),
        plain.stash.as_str(),
        plain.warn.as_str(),
        plain.fork.as_str(),
        plain.loop_mark.as_str(),
        plain.mic.as_str(),
    ]);
    all.extend(plain.files.values().map(String::as_str));
    let found: Vec<String> = all
        .iter()
        .flat_map(|icon| icon.chars())
        .filter(|&c| emoji(c))
        .map(|c| format!("{c} U+{:04X}", u32::from(c)))
        .collect();
    assert!(
        found.is_empty(),
        "普通字符那一套里有 emoji 形的字：{found:?}"
    );
}

#[test]
fn the_table_knows_the_two_reported_glyphs() {
    // 主人截图里画成 emoji 的两个：齿轮 `U+2699`、八个角的星号 `U+2733`。表抄错了这里当场红。
    assert!(emoji('\u{2699}') && emoji('\u{2733}') && emoji('\u{25B6}'));
    assert!(!emoji('⛭') && !emoji('✲') && !emoji('►') && !emoji('$'));
}
