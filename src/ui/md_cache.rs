//! 她的回答排好的 Markdown 行（蓝图 `tui.md`「正文」第 8 条）：同一篇因为悬停之类重排时不用再解析一遍。只留最近用过的
//! 几篇（`layout.json` 的 `markdown_cache`）：按条记着的行已经兜住了没变的那些，这里全留着就是重复的一份
//! （2026-10-01 性能体检：150 轮的会话光这份就 9.9 MB）。

use std::collections::HashMap;

use crate::markdown::MdLine;

/// 原文超过这么多字节的回答不记（压测报告 O17，施工 YC-11，蓝图「量尺」）：排好的行已经是一份，再记一份就是两份；真模型
/// 一条最多 1～1.5 MB，照记。代价是这么大的一篇悬停、卡片到了这类重排时整篇重新解析（4 MB 约零点几秒）。
pub const KEEP_UP_TO: usize = 4 * 1024 * 1024;

/// 最近用过的几篇回答排好的行。
#[derive(Debug)]
pub struct MdCache {
    /// 最多留几篇。
    keep: usize,
    /// 用一次加一，记着的每篇写上最后一次用的时候。
    clock: u64,
    /// 第几条回答 → 排好的样子。
    kept: HashMap<usize, Kept>,
    /// 正在收的那一篇切口前面那一截排好的样子（W-1317，`markdown/stream.rs`）：同一时刻只有一篇在收，记一份。
    head: Option<(usize, Head)>,
}

/// 一篇排好的样子：照什么字（哈希）、多宽排的，最后一次用是什么时候；排的时候问过文件在不在的，记下那时答案变过几次
/// （`probe.rs`，2026-11-28 审计第一批第 7 条：路径照后台问来的画，问回来了这篇要重排，路径才能点）。
#[derive(Debug)]
struct Kept {
    hash: u64,
    width: u16,
    lines: Vec<MdLine>,
    used: u64,
    probed: Option<u64>,
}

/// 正在收的那一篇切口前面那一截：截到第几个字节、这一截的字（哈希）、多宽排的、排好的行，问过文件在不在的同 [`Kept`]。
#[derive(Debug)]
struct Head {
    at: usize,
    hash: u64,
    width: u16,
    lines: Vec<MdLine>,
    probed: Option<u64>,
}

impl MdCache {
    /// 最多留 `keep` 篇（至少一篇：正在收的那一篇每帧都要用）。
    pub fn new(keep: usize) -> Self {
        Self {
            keep: keep.max(1),
            clock: 0,
            kept: HashMap::new(),
            head: None,
        }
    }

    /// 第 `index` 条回答照 `hash`、`width` 排好的行：记着的字、宽度对得上就用记着的，不然用 `render` 现排，记下来；
    /// 超过篇数的丢掉最久没用的那篇。原文（`bytes`）超过 [`KEEP_UP_TO`] 的现排、不记，记过的丢掉。
    pub fn lines(
        &mut self,
        index: usize,
        (hash, bytes): (u64, usize),
        width: u16,
        render: impl FnOnce() -> Vec<MdLine>,
    ) -> Vec<MdLine> {
        // 整篇排的时候切口前那一截已经用不上（写完了，或者长过了切口的上限）：放掉，别再留一份。
        if self.head.as_ref().is_some_and(|(i, _)| *i == index) {
            self.head = None;
        }
        if bytes > KEEP_UP_TO {
            self.kept.remove(&index);
            return render();
        }
        self.clock += 1;
        let used = self.clock;
        if let Some(kept) = self
            .kept
            .get_mut(&index)
            .filter(|k| k.hash == hash && k.width == width)
            .filter(|k| k.probed.is_none_or(|r| r == crate::probe::revision()))
        {
            kept.used = used;
            if kept.probed.is_some() {
                crate::probe::used();
            }
            return kept.lines.clone();
        }
        let (asked, revision) = (crate::probe::asked(), crate::probe::revision());
        let lines = render();
        let probed = (crate::probe::asked() != asked).then_some(revision);
        self.kept.insert(
            index,
            Kept {
                hash,
                width,
                lines: lines.clone(),
                used,
                probed,
            },
        );
        while self.kept.len() > self.keep {
            let oldest = self
                .kept
                .iter()
                .min_by_key(|(_, k)| k.used)
                .map(|(i, _)| *i);
            match oldest {
                Some(i) => self.kept.remove(&i),
                None => break,
            };
        }
        lines
    }

    /// 第 `index` 条回答（正在收的那一篇）`text` 在最后一个切口（`cuts`，`markdown::stream::cuts`）前面那一截排好的
    /// 行（W-1317：每帧只排切口后面那一截）。记着的就是这一截的（`key` 认字）用记着的；记着的是更前面一个切口的、那个
    /// 切口还在，只排两个切口中间那段接上去（字是一段段往后接的，每过一块切口就往后挪一次，原来每挪一次整截重排，
    /// 100 KB 的回答几乎帧帧在重排）；别的照这一截现排。都换掉原来记的。宽度变了、问过的文件答案变了也现排。
    pub fn head(
        &mut self,
        index: usize,
        (text, cuts): (&str, &[usize]),
        width: u16,
        key: impl Fn(&str) -> u64,
        render: impl Fn(&str) -> Vec<MdLine>,
    ) -> Vec<MdLine> {
        let Some(&at) = cuts.last() else {
            return Vec::new();
        };
        let (asked, revision) = (crate::probe::asked(), crate::probe::revision());
        let kept = self
            .head
            .take()
            .filter(|(i, k)| *i == index && k.width == width && k.at <= at)
            .filter(|(_, k)| k.probed.is_none_or(|r| r == revision))
            .filter(|(_, k)| cuts.binary_search(&k.at).is_ok() && k.hash == key(&text[..k.at]))
            .map(|(_, k)| k);
        let (lines, probed) = match kept {
            Some(kept) if kept.at == at => {
                if kept.probed.is_some() {
                    crate::probe::used();
                }
                (kept.lines, kept.probed)
            }
            Some(kept) => {
                let middle = render(&text[kept.at..at]);
                let asked_now = crate::probe::asked() != asked;
                let probed = kept.probed.or(asked_now.then_some(revision));
                (crate::markdown::stream::join(kept.lines, middle), probed)
            }
            None => {
                let lines = render(&text[..at]);
                (lines, (crate::probe::asked() != asked).then_some(revision))
            }
        };
        self.head = Some((
            index,
            Head {
                at,
                hash: key(&text[..at]),
                width,
                lines: lines.clone(),
                probed,
            },
        ));
        lines
    }

    /// 丢掉第 `index` 条回答记着的（整篇的、切口前那一截）：它改成一截一截排了，排好的行一截截记在按条记着的行里
    /// （`rows/reply.rs`），这里再留就是整篇多一份（蓝图「量尺」长回答）。
    pub fn forget(&mut self, index: usize) {
        self.kept.remove(&index);
        if self.head.as_ref().is_some_and(|(i, _)| *i == index) {
            self.head = None;
        }
    }

    /// 全丢掉（施工 LW-20）：换了一个会话，记着的是上一个会话的回答，照第几条认已经对不上、只是占着。
    pub fn clear(&mut self) {
        self.kept = HashMap::new();
        self.head = None;
    }

    /// 记着几篇。
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.kept.len()
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use super::MdCache;

    #[test]
    fn only_the_most_recently_used_replies_are_kept() {
        let renders = Cell::new(0);
        let render = || {
            renders.set(renders.get() + 1);
            Vec::new()
        };
        let mut cache = MdCache::new(2);
        cache.lines(0, (1, 10), 80, render);
        cache.lines(1, (1, 10), 80, render);
        cache.lines(0, (1, 10), 80, render);
        assert_eq!(renders.get(), 2, "第 0 篇用记着的");
        cache.lines(2, (1, 10), 80, render);
        assert_eq!(cache.len(), 2, "只留两篇");
        cache.lines(0, (1, 10), 80, render);
        assert_eq!(renders.get(), 3, "第 0 篇最近用过，留着");
        cache.lines(1, (1, 10), 80, render);
        assert_eq!(renders.get(), 4, "第 1 篇最久没用，丢了，重排");
        cache.lines(1, (2, 10), 80, render);
        cache.lines(1, (2, 10), 60, render);
        assert_eq!(renders.get(), 6, "字、宽度变了都重排");
    }

    #[test]
    fn clearing_forgets_every_reply() {
        let renders = Cell::new(0);
        let render = || {
            renders.set(renders.get() + 1);
            Vec::new()
        };
        let mut cache = MdCache::new(4);
        cache.lines(0, (1, 10), 80, render);
        cache.lines(1, (1, 10), 80, render);
        cache.clear();
        assert_eq!(cache.len(), 0);
        cache.lines(0, (1, 10), 80, render);
        assert_eq!(renders.get(), 3, "清过以后同一篇要重排");
    }

    /// 正在收的那一篇的前半截（W-1317）：同一截用记着的；切口往后挪了、原来的还是切口，只排中间那段；原来的不再是切口、
    /// 宽度变了、换了一篇、清过的照整截现排。
    #[test]
    fn the_head_of_the_streaming_reply_grows_by_the_new_blocks_only() {
        let parts = RefCell::new(Vec::<String>::new());
        let render = |part: &str| {
            parts.borrow_mut().push(part.to_string());
            Vec::new()
        };
        let key = |part: &str| part.len() as u64;
        let text = "a\n\nb\n\nc\n\nd";
        let mut cache = MdCache::new(1);
        cache.head(3, (text, &[3]), 80, key, render);
        cache.head(3, (text, &[3]), 80, key, render);
        cache.lines(0, (9, 10), 80, Vec::new);
        cache.head(3, (text, &[3, 6]), 80, key, render);
        cache.head(3, (text, &[3, 6, 9]), 80, key, render);
        cache.head(3, (text, &[3, 9]), 60, key, render);
        cache.head(3, (text, &[6, 9]), 60, key, render);
        cache.head(3, (text, &[3]), 60, key, render);
        cache.head(4, (text, &[3]), 60, key, render);
        cache.clear();
        cache.head(4, (text, &[3]), 60, key, render);
        cache.head(4, (text, &[6]), 60, key, render);
        assert_eq!(
            *parts.borrow(),
            [
                "a\n\n",
                "b\n\n",
                "c\n\n",
                "a\n\nb\n\nc\n\n",
                "a\n\n",
                "a\n\n",
                "a\n\n",
                "a\n\nb\n\n"
            ],
            "第一次整截；同一截不排；整篇的缓存不挤掉它；往后挪只排中间那段；宽度变了整截；记着的在 9、这回只到 3 的整截；\
             换一篇、清过都整截；原来的 3 不再是切口了也整截"
        );
    }

    /// 几 MB 以上的一篇不记：每次现排，原来记着的（流式时还小）丢掉。
    #[test]
    fn a_huge_reply_is_not_kept() {
        let renders = Cell::new(0);
        let render = || {
            renders.set(renders.get() + 1);
            Vec::new()
        };
        let mut cache = MdCache::new(4);
        cache.lines(0, (1, 10), 80, render);
        assert_eq!(cache.len(), 1);
        let huge = super::KEEP_UP_TO + 1;
        cache.lines(0, (2, huge), 80, render);
        cache.lines(0, (2, huge), 80, render);
        assert_eq!(renders.get(), 3, "每次现排");
        assert_eq!(cache.len(), 0, "记着的那份丢了");
    }
}
