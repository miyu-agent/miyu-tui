//! 流式时只重排最后一块（`stream.rs`）：每个前缀都拿「切开分两截排再接上」和「整篇一起排」逐行比，样子、颜色、
//! 引子、能不能复制都要一样。

use super::stream::{cuts, join};
use super::tests::draw;

/// 几种常见的回答：段落、标题、列表接段落、有序列表、引用、代码块里的空行、表格、分隔线、独占一行的链接、中文。
const SAMPLES: &[&str] = &[
    "# 标题\n\n第一段，**加粗**和`代码`。\n\n第二段很长很长很长很长很长很长很长很长很长很长很长很长很长很长很长很长很长很长。\n\n## 小标题\n\n第三段。\n",
    "开头一段。\n\n- 一\n- 二\n\n  二的续段\n- 三\n\n列表后面的段落。\n\n1. 甲\n2. 乙\n\n3. 丙\n\n收尾。\n",
    "说明：\n\n```rust\nfn main() {\n\n    println!(\"hi\");\n\n}\n```\n\n代码后面。\n\n~~~\n空行\n\n还在代码里\n~~~\n\n完。\n",
    "> 引用一\n>\n> 引用二\n\n正文。\n\n| 名字 | 值 |\n|---|---:|\n| a | 1 |\n| b | 22 |\n\n---\n\nhttps://example.com/a/b\n\n最后一段[链接](https://example.com)。\n",
    "Setext 标题\n===\n\n段落\n第二行\n\n    缩进代码\n\n    还是缩进代码\n\n顶格段落。\n\n* 星号列表\n\n+ 加号列表\n\n10) 括号编号\n\n结束。\n",
    "- [ ] 待办\n- [x] 做完\n\n~~删掉~~的字和 *斜体*。\n\n### 三级\n\n```\n```\n\n- a\n  - b\n    - c\n\n深的列表之后。\n",
];

/// 前缀 `text` 在每一个切口分两截排、接上，都和整篇排的逐行一样（宽度 `width`）：最后一个切口是每帧切的地方，前面的
/// 切口是前半截接着排时原来记着的那一截的尽头。
fn same(text: &str, width: u16) {
    let cuts = cuts(text);
    if cuts.is_empty() {
        return;
    }
    let whole = format!("{:?}", draw(text, width));
    for at in cuts {
        let parts = format!(
            "{:?}",
            join(draw(&text[..at], width), draw(&text[at..], width))
        );
        assert_eq!(parts, whole, "切在第 {at} 字节，宽 {width}：\n{text:?}");
    }
}

/// 每隔 `step` 个字符的前缀都比（流式时字是一段段来的，切在哪个字后面都可能）。
fn every_prefix(text: &str, step: usize) {
    for (end, _) in text.char_indices().step_by(step).chain([(text.len(), ' ')]) {
        for width in [24, 80] {
            same(&text[..end], width);
        }
    }
}

#[test]
fn every_prefix_of_the_samples_splits_into_the_same_lines() {
    for sample in SAMPLES {
        every_prefix(sample, 1);
    }
}

#[test]
fn a_long_answer_has_a_cut_near_its_end() {
    let text = "第一段。\n\n第二段。\n\n- 列表\n- 列表\n\n第三段还在写";
    let at = *cuts(text).last().expect("有切口");
    assert_eq!(&text[at..], "第三段还在写", "切在最后一块前面");
}

#[test]
fn risky_writing_is_laid_out_whole() {
    for text in [
        "一段[^1]。\n\n二段。\n\n[^1]: 脚注\n",
        "一段[a]。\n\n二段。\n\n[a]: https://example.com\n",
        "<details>\n<summary>标题</summary>\n\n里面\n\n</details>\n\n后面。\n",
        "公式：\n\n$$\na\n\nb\n$$\n\n后面。\n",
        "公式：\n\n\\[\na\n\\]\n\n后面。\n",
    ] {
        assert!(cuts(text).is_empty(), "{text:?}");
    }
}

#[test]
fn no_cut_inside_a_fence_or_before_a_list_or_quote() {
    assert!(cuts("```\na\n\nb").is_empty(), "围栏没关");
    assert!(cuts("- a\n\n- b").is_empty(), "后面是列表");
    assert!(cuts("> a\n\n> b").is_empty(), "后面是引用");
    assert!(cuts("a\n\n    b").is_empty(), "后面是缩进");
}

/// 随机拼的回答（固定种子）：段落、标题、几种列表和续行、引用、代码围栏、表格、分隔线、链接、引用式链接、脚注，
/// 空行多少都随机。
#[test]
fn random_answers_split_into_the_same_lines() {
    const PIECES: &[&str] = &[
        "一段普通的字，有**粗**有*斜*有`码`。",
        "A longer English paragraph that wraps across a few lines when the width is narrow enough.",
        "# 标题",
        "## Heading two",
        "- 甲\n- 乙",
        "- 外\n  - 内\n  - 内二",
        "1. one\n2. two",
        "3. three",
        "> 引用\n> 第二行",
        ">",
        "```py\nx = 1\n\ny = 2\n```",
        "```\n未关的围栏也可以",
        "| a | b |\n|---|---|\n| 1 | 2 |",
        "---",
        "***",
        "https://example.com/path",
        "[链接](https://example.com) 在句中。",
        "    缩进的代码",
        "段落\n紧接的第二行",
        "    ",
        "Setext\n---",
        "- [x] 勾",
        // 跨块的写法（`stream.rs` 碰到就整篇照旧排）：引用式链接和它的定义、脚注、懒续行的列表。
        "见[文档][d]。",
        "[d]: https://example.com/doc",
        "有脚注[^n]。",
        "[^n]: 脚注的字",
        "- 列表项\n懒续行接在项里",
        "1. 有序\n\n   有序的续段",
        "| 左 | 中 | 右 |\n|:--|:-:|--:|\n| 1 | 2 | 3 |\n| 长一点的格子 | b | c |",
        "~~~md\n# 围栏里的标题\n\n- 围栏里的列表\n~~~",
    ];
    const SEPS: &[&str] = &["\n", "\n\n", "\n\n\n", "\n \n"];
    let mut seed: u64 = 0x2026_1203;
    let mut next = |n: usize| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(seed >> 33).unwrap_or(0) % n
    };
    for _ in 0..30 {
        let mut text = String::new();
        for _ in 0..(3 + next(6)) {
            text.push_str(PIECES[next(PIECES.len())]);
            text.push_str(SEPS[next(SEPS.len())]);
        }
        every_prefix(&text, 4);
    }
}
