//! 思考摘要的标题、收着时那一小段的原文（蓝图「时间线」第 5 条，2026-12-15 照网页 77ce3b7b 的 `words.test.js`）。

use crate::transcript::{Step, StepKind};

fn thought(text: &str) -> Step {
    Step::new(StepKind::Thought { text: text.into() })
}

/// 同一步的字接着长一截（流式来的 `model.delta`）。
fn grow(step: &mut Step, more: &str) {
    if let StepKind::Thought { text } = &mut step.kind {
        text.push_str(more);
    }
}

const SUMMARY: &str = "**Planning the search**\n\nI need to look at the files first.\n\n**Checking file sizes**\n\nNow the sizes.";

#[test]
fn the_title_is_the_last_bold_line_and_the_peek_leaves_titles_out() {
    let step = thought(SUMMARY);
    assert_eq!(step.thought_title(), Some("Checking file sizes"));
    let peek = step.thought_peek(160);
    assert!(
        !peek.contains("Planning") && !peek.contains("Checking"),
        "{peek}"
    );
    assert!(peek.ends_with("Now the sizes."), "{peek}");
}

#[test]
fn bold_inside_a_sentence_and_a_half_written_title_do_not_count() {
    assert_eq!(thought("I think **this** matters.").thought_title(), None);
    // 前面不是空行的整行加粗也不算：标题要单独成段。
    assert_eq!(
        thought("first\n**Not a title**\nmore").thought_title(),
        None
    );
    let half = thought("**Plan**\n\nfirst part\n\n**Check");
    assert_eq!(half.thought_title(), Some("Plan"), "半截的还不是标题");
    assert!(
        !half.thought_peek(160).contains("Check"),
        "半截的标题不进那一小段"
    );
}

#[test]
fn a_streaming_thought_follows_the_newest_title() {
    let mut step = thought("**First**\n\nsome");
    assert_eq!(step.thought_title(), Some("First"));
    grow(&mut step, " words\n\n**Sec");
    assert_eq!(step.thought_title(), Some("First"));
    grow(&mut step, "ond**");
    assert_eq!(step.thought_title(), Some("Second"), "最后一行写完就算");
    // 认过的最后一行又接着长成了句子：那一行不再是标题，退回前一个。
    grow(&mut step, " is next");
    assert_eq!(step.thought_title(), Some("First"));
    grow(&mut step, "\n\n**Third**\n\nmore");
    assert_eq!(step.thought_title(), Some("Third"));
    // 字换了一段（不是接着长的）：从头认。
    step.kind = StepKind::Thought {
        text: "plain".into(),
    };
    assert_eq!(step.thought_title(), None);
}

#[test]
fn the_peek_is_the_end_of_the_text_without_markdown_marks() {
    let step = thought(
        "# Plan\n\n- read `src/a.rs`\n> see [the docs](https://x.test)\n\n  **bold**   and __under__",
    );
    assert_eq!(
        step.thought_peek(160),
        "Plan read src/a.rs see the docs bold and under"
    );
    // 想得长的只看末尾那一截：前面的不进来。
    let long = thought(&format!("HEAD {}", "word ".repeat(400)));
    let peek = long.thought_peek(10);
    assert!(!peek.contains("HEAD") && peek.ends_with("word"), "{peek}");
}
