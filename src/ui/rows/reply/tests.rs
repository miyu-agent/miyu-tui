//! 长回答一截一截排（[`super::parts`]）：什么时候切、切在哪，一截截排出来接上和整篇一起排的一模一样。

use super::{PART, long_reply, part_rows, parts};
use crate::transcript::{Entry, Kind};
use crate::ui::test_support::{Fixture, fresh_rows};

fn reply(id: u64, text: String) -> Entry {
    Entry::new(id, Kind::Reply, text)
}

#[test]
fn only_a_long_reply_with_cuts_is_laid_in_parts() {
    assert_eq!(parts(&reply(1, long_reply(PART / 2))), None, "短的整篇排");
    let long = reply(1, long_reply(5 * PART));
    let found = parts(&long).expect("长的一截截排");
    let body = long.text.trim_matches('\n');
    assert_eq!(found.first().map(|r| r.start), Some(0));
    assert_eq!(
        found.last().map(|r| r.end),
        Some(body.len()),
        "首尾相接到末尾"
    );
    assert!(
        found.windows(2).all(|w| w[0].end == w[1].start),
        "一截接一截"
    );
    assert!(
        found[..found.len() - 1].iter().all(|r| r.len() >= PART),
        "除了最后一截都至少 PART 长"
    );
    let risky = reply(
        1,
        format!("{}\n\n脚注[^1]\n\n[^1]: 注\n", long_reply(5 * PART)),
    );
    assert_eq!(parts(&risky), None, "拿不准的写法整篇排");
    let one_block = reply(1, format!("```\n{}```\n", "一行代码\n".repeat(PART)));
    assert_eq!(parts(&one_block), None, "找不到切口的整篇排");
}

#[test]
fn while_streaming_the_parts_before_the_last_one_stay_put() {
    // 字只往后接：前面那几截的范围不变，后面接的字只落在最后一截里（或者多出新的一截）。
    let text = long_reply(6 * PART);
    let mut before: Option<Vec<std::ops::Range<usize>>> = None;
    for end in (PART..text.len()).step_by(PART / 3) {
        let end = text.floor_char_boundary(end);
        let now = parts(&reply(1, text[..end].to_string())).unwrap_or_default();
        if let Some(before) = &before
            && let Some((_, settled)) = before.split_last()
        {
            assert_eq!(
                &now[..settled.len()],
                settled,
                "到 {end} 字节，前面那几截没动"
            );
        }
        before = Some(now);
    }
}

#[test]
fn parts_laid_one_by_one_match_the_whole_reply() {
    let f = Fixture::new();
    let ctx = f.ctx();
    let entry = reply(1, long_reply(4 * PART));
    let whole: Vec<(String, bool, bool)> = fresh_rows(std::slice::from_ref(&entry), &ctx)
        .iter()
        .map(|r| (r.line.to_string(), r.joined, r.copy))
        .collect();
    let pieces: Vec<(String, bool, bool)> = parts(&entry)
        .expect("一截截排")
        .into_iter()
        .flat_map(|range| part_rows(0, &entry, &ctx, range))
        .map(|r| (r.line.to_string(), r.joined, r.copy))
        .collect();
    assert_eq!(pieces.len(), whole.len(), "行数一样");
    assert_eq!(pieces, whole, "逐行一样");
}
