use ratatui::style::Style;

use super::rows;
use crate::drawer::Exchange;
use crate::theme;
use crate::transcript::{Entry, Kind};
use crate::ui::test_support::Fixture;

fn answered(pairs: &[(&str, &str)]) -> Entry {
    let mut entry = Entry::new(
        1,
        Kind::Answered,
        format!("你回答了 {} 个问题", pairs.len()),
    );
    entry.answers = pairs
        .iter()
        .map(|(q, a)| Exchange {
            question: (*q).into(),
            answer: (*a).into(),
        })
        .collect();
    entry
}

/// 2026-12-07 主人经 LiteMiyu 转来：「提问，选择了回答之后显示的不是问题和回答」。一问一答：问题原文暗色一行，下面
/// 「→ 回答」照常的颜色，几问之间空一行；头一行暗色，上下各一行空竖线。
#[test]
fn answers_show_each_question_then_its_answer() {
    let f = Fixture::new();
    let entry = answered(&[
        ("接下来做什么？", "只是看看"),
        ("用哪个库？", "serde（补充：要快）"),
    ]);
    let got = rows(&entry, &f.ctx());
    let text: Vec<String> = got.iter().map(|r| r.line.to_string()).collect();
    let bar = f.config.layout.user_bar.trim_end();
    assert_eq!(
        text.first().map(|t| t.trim()),
        Some(bar),
        "上面一行空竖线：{text:?}"
    );
    assert_eq!(
        text.last().map(|t| t.trim()),
        Some(bar),
        "下面一行空竖线：{text:?}"
    );
    assert_eq!(text.len(), 8, "{text:?}");
    assert!(text[1].contains("你回答了 2 个问题"), "{text:?}");
    assert!(text[2].contains("接下来做什么？"), "{text:?}");
    assert!(text[3].contains("→ 只是看看"), "{text:?}");
    assert_eq!(text[4].trim(), bar, "几问之间空一行：{text:?}");
    assert!(text[5].contains("用哪个库？"), "{text:?}");
    assert!(text[6].contains("→ serde（补充：要快）"), "{text:?}");
    let style = |row: usize| got[row].line.spans.last().map(|s| s.style);
    assert_eq!(style(1), Some(theme::dim()), "头一行暗色");
    assert_eq!(style(2), Some(theme::dim()), "问题暗色");
    assert_eq!(style(3), Some(Style::new()), "回答照常的颜色");
}

/// 问题长的照宽度折行，整句都在、不截；自己写的几行照原样分行，后面几行和「→」后面的字对齐。
#[test]
fn a_long_question_wraps_whole_and_typed_lines_line_up_after_the_arrow() {
    let f = Fixture::new();
    let question = "这条规则只对这个项目生效，还是写进全局配置以后每个项目都照它办？写进全局的话以后要改得去配置文件里改。";
    let entry = answered(&[(question, "先不写\n等我想好")]);
    let ctx = crate::ui::rows::Ctx {
        width: 20,
        ..f.ctx()
    };
    let got = rows(&entry, &ctx);
    let content: Vec<String> = got.iter().map(|r| r.plain()).collect();
    let asked: Vec<&String> = content[2..content.len() - 3].iter().collect();
    assert!(asked.len() > 1, "长问题折成几行：{content:?}");
    let joined: String = asked.iter().map(|s| s.as_str()).collect();
    assert_eq!(joined, question, "问题整句都在：{content:?}");
    let n = content.len();
    assert_eq!(content[n - 3], "→ 先不写", "{content:?}");
    assert_eq!(
        content[n - 2],
        "等我想好",
        "自己写的第二行另起一行，不挤成 ↵：{content:?}"
    );
    let x = |row: usize| got[row].content_x;
    assert_eq!(x(n - 2), x(n - 3) + 2, "第二行和「→」后面的字对齐");
}
