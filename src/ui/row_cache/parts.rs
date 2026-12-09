//! 按条记着的行一截一截记（蓝图 `tui.md`「正文」第 8 条、「量尺」长回答）：长回答一截一个单位（`reply::parts`，流式时也切），
//! 各记各的行、各放各的；别的条目整条一个单位。

use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::ops::Range;
use std::rc::Rc;

use crate::transcript::{Entry, Kind};
use crate::ui::rows::reply::{self, PART};
use crate::ui::rows::{self, Ctx, Row};

/// 记着的一块的键：条目的编号、第几截（整条一起排的只有第 0 截）。
pub(super) type Key = (u64, u32);

/// 排的一个单位：第几条、第几截，一截截排的另有这一截的字节范围（`reply::parts`）、是不是最后一截。
#[derive(Debug, Clone)]
pub(super) struct Unit {
    pub i: usize,
    pub part: u32,
    range: Option<Range<usize>>,
    last: bool,
}

impl Unit {
    /// 记着的那一块的键。
    pub fn key(&self, entry: &Entry) -> Key {
        (entry.id, self.part)
    }

    /// 是这一条的第一块：条目之间的空行加在它前面。
    pub fn first(&self) -> bool {
        self.part == 0
    }

    /// 整条排的、一截截排的最后一截，排好就留着行；前面那几截排的时候只记行数，视口要的由 `fill` 现排（排一篇长回答的
    /// 那一帧不整篇留着，峰值只多一截）。
    pub fn keeps(&self) -> bool {
        self.range.is_none() || self.last
    }

    /// 这一块的字：一截截排的是这一截，别的是整条的。
    pub fn text<'a>(&self, entry: &'a Entry) -> &'a str {
        match &self.range {
            Some(range) => &reply::body(entry)[range.clone()],
            None => &entry.text,
        }
    }

    /// 排这一块。
    pub fn rows(&self, entry: &Entry, ctx: &Ctx) -> Vec<Row> {
        match &self.range {
            Some(range) => reply::part_rows(self.i, entry, ctx, range.clone()),
            None => rows::entry_rows(self.i, entry, ctx),
        }
    }

    /// 这一条的指纹（`fingerprint`）再加上是哪一截：截的范围变了（字变了）也重排。
    pub fn mix(&self, key: Option<u64>) -> Option<u64> {
        let key = key?;
        if self.range.is_none() {
            return Some(key);
        }
        let mut h = DefaultHasher::new();
        (key, self.part, &self.range).hash(&mut h);
        Some(h.finish())
    }
}

/// 照什么字切的（[`sign`]）、切成的几截。
type Cut = (u64, Rc<[Range<usize>]>);

/// 每一条长回答切成的几截，照字记着：每帧都要拆成单位，一篇 1 MiB 的回答不每帧从头找一遍切口。
#[derive(Debug, Default)]
pub(super) struct Splits {
    /// 条目的编号 → 怎么切的。
    memo: HashMap<u64, Cut>,
}

/// 认字：长短、末尾 64 字节（字只往后接，同 `fingerprint`）。
fn sign(entry: &Entry) -> u64 {
    let text = entry.text.as_bytes();
    let mut h = DefaultHasher::new();
    (text.len(), &text[text.len().saturating_sub(64)..]).hash(&mut h);
    h.finish()
}

impl Splits {
    /// 第 `i` 条拆成的单位：一截截排的每一截一个，别的整条一个。
    pub fn units(&mut self, i: usize, entry: &Entry) -> Vec<Unit> {
        let whole = || {
            vec![Unit {
                i,
                part: 0,
                range: None,
                last: true,
            }]
        };
        // 不会切的不记：短的、不是回答的。
        if entry.kind != Kind::Reply || entry.segment.is_some() || entry.text.len() <= PART {
            return whole();
        }
        let sign = sign(entry);
        let ranges = match self.memo.get(&entry.id) {
            Some((s, ranges)) if *s == sign => ranges.clone(),
            _ => {
                let ranges: Rc<[Range<usize>]> = reply::parts(entry).unwrap_or_default().into();
                self.memo.insert(entry.id, (sign, ranges.clone()));
                ranges
            }
        };
        if ranges.is_empty() {
            return whole();
        }
        let n = ranges.len();
        ranges
            .iter()
            .enumerate()
            .map(|(p, range)| Unit {
                i,
                part: u32::try_from(p).unwrap_or(u32::MAX),
                range: Some(range.clone()),
                last: p + 1 == n,
            })
            .collect()
    }

    /// 只留还在的条目（`seen` 是编号）。
    pub fn retain(&mut self, seen: &HashSet<Key>) {
        self.memo.retain(|id, _| seen.contains(&(*id, 0)));
    }
}
