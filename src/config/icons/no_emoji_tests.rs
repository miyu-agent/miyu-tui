//! 出厂画在界面上的字里没有能画成 emoji 的（蓝图 `tui.md`「图标」第 2、6 条，2026-12-01 主人报：Windows Terminal、PowerShell
//! 里「已思考」前面的 `✳`、「读取」前面的 `⚙` 画成了彩色 emoji；12-02 又报底栏「只读」左边的 `⏸`）。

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

/// 出厂会画在界面上的字（2026-12-02 主人在 Windows 上报：底栏「只读」左边的 `⏸` 画成了蓝色的 emoji 方块，原来这条只查普通
/// 字符那一套，级别图标不在里面）：三套图标的每一个、编进程序的级别图标，加上仓库 `resources/`、`packages/` 下每一份 JSON 里的
/// 每一个字符串（默认主题的记号、布局、时间线、公式、给人看的字……；`_` 开头的键是写给人看的说明，不画）。
#[test]
fn no_shipped_glyph_has_an_emoji_form() {
    let mut found = Vec::new();
    let mut look = |place: &str, text: &str| {
        for c in text.chars().filter(|&c| emoji(c)) {
            found.push(format!("{place}：{c} U+{:04X}", u32::from(c)));
        }
    };
    for set in builtin().unwrap() {
        let mut all = every_icon(&set);
        all.extend([
            set.pin.as_str(),
            set.stash.as_str(),
            set.warn.as_str(),
            set.fork.as_str(),
            set.loop_mark.as_str(),
            set.mic.as_str(),
        ]);
        all.extend(set.files.values().map(String::as_str));
        for icon in all {
            look(&format!("图标 {}", set.name), icon);
        }
    }
    let config = crate::config::Config::builtin().unwrap();
    for (level, icon) in &config.layout.level_icons {
        look(&format!("级别图标 {level:?}"), icon);
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    for dir in ["resources", "packages"] {
        for file in json_files(&root.join(dir)) {
            let text = std::fs::read_to_string(&file).unwrap();
            let value: serde_json::Value = serde_json::from_str(&text).unwrap();
            let place = file.strip_prefix(root).unwrap().display().to_string();
            strings(&value, &mut |s| look(&place, s));
        }
    }
    assert!(found.is_empty(), "出厂的字里有 emoji 形的：{found:#?}");
}

/// `dir` 下面（一层层往下）每一份 `.json`。
fn json_files(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    let mut dirs = vec![dir.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
            } else if path.extension().is_some_and(|e| e == "json") {
                out.push(path);
            }
        }
    }
    out
}

/// 一份 JSON 里的每一个字符串（键名不算），`_` 开头的键下面的不算。
fn strings(value: &serde_json::Value, each: &mut impl FnMut(&str)) {
    match value {
        serde_json::Value::String(s) => each(s),
        serde_json::Value::Array(list) => list.iter().for_each(|v| strings(v, each)),
        serde_json::Value::Object(map) => map
            .iter()
            .filter(|(k, _)| !k.starts_with('_'))
            .for_each(|(_, v)| strings(v, each)),
        _ => {}
    }
}

#[test]
fn the_table_knows_the_two_reported_glyphs() {
    // 主人截图里画成 emoji 的两个：齿轮 `U+2699`、八个角的星号 `U+2733`。表抄错了这里当场红。
    assert!(emoji('\u{2699}') && emoji('\u{2733}') && emoji('\u{25B6}'));
    assert!(!emoji('⛭') && !emoji('✲') && !emoji('►') && !emoji('$'));
    // 12-02 底栏的只读 `⏸`、待办做完的 `☑`、列表的 `▪`：都在表里；换上的几个不在。
    assert!(emoji('\u{23F8}') && emoji('\u{2611}') && emoji('\u{25AA}') && emoji('\u{2194}'));
    assert!(!emoji('ǁ') && !emoji('☒') && !emoji('■') && !emoji('⟷') && !emoji('▣'));
}
