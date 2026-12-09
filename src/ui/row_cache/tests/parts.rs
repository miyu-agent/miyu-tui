//! 长回答一截一截记（`parts.rs`，蓝图「量尺」长回答）：排的那一帧只留最后一截的行，别的只记行数；几何和整份
//! 排的一样；视口要的那几截补出来和整份排的一样；离视口远的那几截放掉，留着的只是附近几截。

use std::cell::RefCell;
use std::ops::Range;

use super::super::{Plan, RowCache, build, fill, shed_far};
use crate::transcript::{Entry, Kind};
use crate::ui::rows::reply::{PART, long_reply};
use crate::ui::test_support::{Fixture, fresh_rows};

/// 你说的一句、她的一篇长回答。
fn talk() -> Vec<Entry> {
    vec![
        Entry::new(1, Kind::User, "写一篇长的".into()),
        Entry::new(2, Kind::Reply, long_reply(6 * PART)),
    ]
}

/// 只有一段行号。
fn only(rows: Range<usize>) -> Vec<Range<usize>> {
    vec![rows]
}

/// 留着行的那几块一共几行。
fn kept_rows(cache: &RefCell<RowCache>) -> usize {
    cache.borrow().kept_rows().map(<[_]>::len).sum()
}

#[test]
fn a_long_reply_keeps_only_the_parts_near_the_viewport() {
    let f = Fixture::new();
    let ctx = f.ctx();
    let entries = talk();
    let fresh = fresh_rows(&entries, &ctx);
    let cache = RefCell::new(RowCache::default());
    let mut rows = build(&entries, &ctx, &cache, Plan::all());
    assert!(cache.borrow().kept_len() > 3, "一截一块");
    assert_eq!(rows.len(), fresh.len(), "几何和整份排的一样");
    let user = fresh_rows(&entries[..1], &ctx).len();
    assert_eq!(
        (rows.start_of(1), rows.end_of(1)),
        (Some(user + 1), Some(fresh.len()))
    );
    let tail = kept_rows(&cache);
    assert!(tail < fresh.len() / 3, "排的那一帧只留最后一截：{tail} 行");
    assert!(rows.get(user + 2).is_none(), "前面那几截只有行数");
    // 视口在回答开头：要的那几截补出来，和整份排的逐行一样。
    let filled = fill(&entries, &ctx, &cache, &mut rows, &only(0..80), &[]);
    assert!(filled.laid >= 1 && !filled.moved);
    let shown: Vec<String> = rows
        .window(0, 80)
        .map(|(_, r)| r.line.to_string())
        .collect();
    let whole: Vec<String> = fresh[..80].iter().map(|r| r.line.to_string()).collect();
    assert_eq!(shown, whole);
    // 下一帧什么都没变：一块都不排。
    build(&entries, &ctx, &cache, Plan::all());
    assert_eq!(cache.borrow().rebuilt, 0);
    // 补满再放：离视口远的那几截放掉，只剩开头附近和末尾那一截。
    let mut rows = build(&entries, &ctx, &cache, Plan::all());
    let len = rows.len();
    fill(&entries, &ctx, &cache, &mut rows, &only(0..len), &[]);
    let all: Vec<String> = rows.present().map(|r| r.line.to_string()).collect();
    let want: Vec<String> = fresh.iter().map(|r| r.line.to_string()).collect();
    assert_eq!(all, want, "全部补出来和整份排的一样");
    shed_far(&entries, &cache, &mut rows, &[0..80, len - 40..len], &[]);
    let near = kept_rows(&cache);
    assert!(near < len / 2, "放掉以后留 {near} 行，一共 {len} 行");
    assert_eq!(rows.len(), len, "几何不变");
    assert!(rows.get(0).is_some() && rows.get(len - 1).is_some());
}

#[test]
fn while_streaming_only_the_last_part_is_laid_again() {
    // 流式时字一截截往后接：每帧只重排最后一截（多出新的一截的那一帧再加一截），排出来的和整篇排的一样。
    let f = Fixture::new();
    let mut ctx = f.ctx();
    ctx.writing = Some(2);
    let text = long_reply(5 * PART);
    let cache = RefCell::new(RowCache::default());
    let mut most = 0;
    for end in (PART..text.len()).step_by(PART / 4) {
        let end = text.floor_char_boundary(end);
        let entries = vec![
            Entry::new(1, Kind::User, "写一篇长的".into()),
            Entry::new(2, Kind::Reply, text[..end].to_string()),
        ];
        let mut rows = build(&entries, &ctx, &cache, Plan::all());
        if end > PART {
            most = most.max(cache.borrow().rebuilt);
        }
        let len = rows.len();
        fill(&entries, &ctx, &cache, &mut rows, &only(0..len), &[]);
        let all: Vec<String> = rows.present().map(|r| r.line.to_string()).collect();
        let fresh: Vec<String> = fresh_rows(&entries, &ctx)
            .iter()
            .map(|r| r.line.to_string())
            .collect();
        assert_eq!(all, fresh, "到 {end} 字节，和整篇排的一样");
    }
    assert!(most <= 2, "一帧最多重排 {most} 块");
}
