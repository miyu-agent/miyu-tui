//! 思考那一行写思考摘要的标题、收着又没有滚着的预览时接那一小段（蓝图「时间线」第 5 条，2026-12-15 照网页 77ce3b7b）。

use std::time::Instant;

use super::{command, rows, segment, step};
use crate::core::ToolStatus;
use crate::transcript::{Segment, Step, StepKind};
use crate::ui::test_support::Fixture;

const SUMMARY: &str = "**Planning the search**\n\nI need to look at the files first.\n\n**Checking file sizes**\n\nNow the sizes.";

/// 转圈那一格（两列）：内容从它后面起，能写 `Fixture` 的 60 列。
const SLOT: usize = 2;

/// 一段做完、人点开的：想了 2 秒的思考，后面一条命令。
fn opened(thought: Step) -> Segment {
    let t0 = Instant::now();
    segment(vec![thought, command(t0, 2, ToolStatus::Ok)], Some(true))
}

fn done(text: &str) -> Step {
    step(
        StepKind::Thought { text: text.into() },
        Instant::now(),
        0,
        2,
    )
}

/// 思考那一行（第一个带 `2.0s` 的；收起那一行写的是整段的用时）。
fn thought_row(seg: &Segment, f: &Fixture) -> String {
    super::text(&rows(0, seg, &f.ctx()))
        .into_iter()
        .find(|l| l.contains("2.0s"))
        .unwrap()
}

#[test]
fn a_summary_names_the_row_with_its_newest_title_while_thinking_and_after() {
    let f = Fixture::new();
    let row = thought_row(&opened(done(SUMMARY)), &f);
    assert!(row.contains("Checking file sizes · 2.0s"), "{row}");
    assert!(
        !row.contains("已思考") && !row.contains("Planning"),
        "{row}"
    );
    // 在想的一样：名字换成标题，照样走表。
    let mut live = segment(Vec::new(), None);
    live.finished = false;
    live.steps.push(Step::new(StepKind::Thought {
        text: SUMMARY.into(),
    }));
    let first = super::text(&rows(0, &live, &f.ctx()))[0].clone();
    assert!(first.contains("Checking file sizes · 0.0s"), "{first}");
    assert!(!first.contains("思考中"), "{first}");
}

#[test]
fn without_a_rolling_preview_the_row_peeks_at_the_end_of_the_thought() {
    let mut f = Fixture::new();
    f.config.timeline.thought_rows = 0;
    let text = format!(
        "start {} the very end",
        "thinking about sorting ".repeat(20)
    );
    let row = thought_row(&opened(done(&text)), &f);
    let (head, peek) = row.split_once("· …").expect(&row);
    assert!(head.contains("已思考 · 2.0s"), "{row}");
    assert!(peek.ends_with("the very end"), "{row}");
    // 一行放得下多少放多少：不折行、不超宽；截在英文词中间的那半个词不要。
    assert!(
        unicode_width::UnicodeWidthStr::width(row.as_str()) <= SLOT + 60,
        "{row}"
    );
    let first = peek.split(' ').next().unwrap();
    assert!(
        ["thinking", "about", "sorting"].contains(&first),
        "{first}: {row}"
    );
    // 标题行不进那一小段。
    let row = thought_row(&opened(done(SUMMARY)), &f);
    let peek = row.split_once("2.0s").unwrap().1;
    assert!(
        row.ends_with("Now the sizes.") && !peek.contains("Planning"),
        "{row}"
    );
}

#[test]
fn a_rolling_preview_below_means_no_peek_on_the_row() {
    // 滚着的预览露着时同一截字不写两遍（同网页）。
    let f = Fixture::new();
    let row = thought_row(&opened(done("look at the files first")), &f);
    assert!(
        row.contains("已思考 · 2.0s") && !row.contains("files"),
        "{row}"
    );
}

#[test]
fn a_long_title_is_cut_before_the_time() {
    let mut f = Fixture::new();
    f.config.timeline.thought_rows = 0;
    let title = "Investigating why the sorting benchmark is slower than expected";
    let row = thought_row(&opened(done(&format!("**{title}**\n\nbody"))), &f);
    assert!(row.contains("… · 2.0s"), "{row}");
    assert!(
        unicode_width::UnicodeWidthStr::width(row.as_str()) <= SLOT + 60,
        "{row}"
    );
}

#[test]
fn a_summary_paragraph_without_a_bold_title_is_not_a_title_and_the_row_peeks() {
    // 2026-12-16 主人：opencode go 的 deepseek-v4.1-flash 发来一段 500 多字的 reasoning summary，没有加粗标题；拿最后一段当
    // 标题，那一行在「半句当标题」和「思考中 · 窥视」之间来回跳（「那边不应该显示正常内容」）。没有加粗标题的一律照旧。
    let mut f = Fixture::new();
    f.config.timeline.thought_rows = 0;
    let text = "The user wants three separate ls commands, each in its own call.";
    let mut live = segment(Vec::new(), None);
    live.finished = false;
    live.steps
        .push(Step::new(StepKind::Thought { text: text.into() }));
    let row = super::text(&rows(0, &live, &f.ctx()))[0].clone();
    let (head, peek) = row.split_once("0.0s").expect(&row);
    assert!(
        head.contains("思考中") && !head.contains("The user"),
        "{row}"
    );
    assert!(peek.ends_with("each in its own call."), "{row}");
}
