//! 正文里的链接、本机路径（蓝图 `tui.md`「鼠标」）：本机路径悬停加下划线，指针挪开就去掉，挪到正文外面（左边的空白、
//! 输入框）也一样（2026-10-13 验收 T-225：挪到左边的空白处，下划线和手形指针都留着）；链接平时就带（UL-1）。

mod support;

use std::time::Duration;

use miyu_session::testkit::{Play, Script};
use support::Home;

/// 鼠标挪到第 `row` 行第 `col` 列（从 0 数，SGR 报法）。
fn hover(tui: &mut support::Tui, row: u16, col: u16) {
    tui.send(format!("\x1b[<35;{};{}M", col + 1, row + 1).as_bytes());
    tui.pump(Duration::from_millis(400));
}

/// 第 `row` 行里 `word` 头一个字的列（照格子找，宽字占两格）。
fn column(tui: &support::Tui, row: u16, word: &str) -> u16 {
    let chars: Vec<String> = word.chars().map(String::from).collect();
    (0..200)
        .find(|&c| (0..chars.len()).all(|k| tui.cell(row, c + k as u16) == chars[k]))
        .unwrap_or_else(|| panic!("找得到 {word}"))
}

/// 本机路径悬停加下划线，指针挪开、挪到左边的空白就去掉（T-225）；链接平时就带，挪开也还在（UL-1，2026-12-04 主人照
/// LiteMiyu 定）。
#[test]
fn a_path_loses_its_underline_when_the_pointer_leaves_and_a_link_keeps_it() {
    // 回答里写一个真有的本机文件（路径要在才认，`markdown/paths.rs`）；macOS 的 /var 是链接，照真实路径写。
    let dir = std::env::temp_dir().canonicalize().unwrap();
    let file = dir.join(format!("ul1-{}.txt", std::process::id()));
    std::fs::write(&file, "x").unwrap();
    let path = file.display().to_string();
    let home = Home::new(Script::new([Play::Says(Box::leak(
        format!("看这里：https://example.com/page 就行\n\n{path}").into_boxed_str(),
    ))]));
    // 路径单独一段、终端放宽：macOS 的临时目录很长，和链接写在一行会折到下一行（12-04 CI 只 macOS 红）。
    let mut tui = home.tui_wide("zh_CN.UTF-8", 160);
    tui.say("给个链接");
    let name = file.file_name().unwrap().to_string_lossy().to_string();
    tui.wait_for(&name);
    let lines = tui.lines();
    let row_of = |word: &str| {
        let row = lines.iter().rposition(|l| l.contains(word));
        u16::try_from(row.unwrap_or_else(|| panic!("画出来了 {word}：\n{}", lines.join("\n"))))
            .unwrap()
    };
    let (row, path_row) = (row_of("example.com/page"), row_of(&name));
    let link = column(&tui, row, "example");
    let at = column(&tui, path_row, &name);
    assert!(tui.underlined(row, link), "链接平时就带下划线");
    assert!(!tui.underlined(path_row, at), "本机路径平时不带");
    hover(&mut tui, path_row, at);
    assert!(tui.underlined(path_row, at), "悬停加下划线");
    hover(&mut tui, path_row, 1);
    assert!(
        !tui.underlined(path_row, at),
        "挪到左边的空白处，下划线去掉"
    );
    assert!(tui.underlined(row, link), "链接挪开了也带着");
    std::fs::remove_file(&file).expect("删得掉");
}
