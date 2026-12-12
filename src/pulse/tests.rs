//! 运行状态行的词（蓝图 `tui.md`「运行状态行和排队的消息」第 1 条）：一阵事件忙完再换、没停够等停够、
//! 没有事件到点也换、按这一轮跑了多久分档、新的一轮从头挑。

use std::time::{Duration, Instant};

use super::{Pulse, Tier, Words};

/// 范围的两头一样：测试里停多久是定的。
fn words() -> Words {
    Words {
        dwell_ms: [12_000, 12_000],
        quiet_ms: 2000,
        idle_ms: [30_000, 30_000],
        tiers: vec![
            Tier {
                after: 0,
                words: vec!["甲".into(), "乙".into(), "丙".into()],
            },
            Tier {
                after: 60,
                words: vec!["久一".into(), "久二".into()],
            },
        ],
    }
}

fn at(t0: Instant, ms: u64) -> Instant {
    t0 + Duration::from_millis(ms)
}

/// 没等过人：跑了多久就是从开头到现在。
trait Word {
    fn word(&mut self, turn: Instant, beat: usize, now: Instant, words: &Words) -> &str;
}

impl Word for Pulse {
    fn word(&mut self, turn: Instant, beat: usize, now: Instant, words: &Words) -> &str {
        let ran = now.saturating_duration_since(turn);
        self.word_after(turn, ran, beat, now, words)
    }
}

#[test]
fn a_burst_of_events_changes_the_word_once_it_is_quiet_and_the_word_has_stayed() {
    let w = words();
    let mut p = Pulse::new(7);
    let t0 = Instant::now();
    let first = p.word(t0, 0, t0, &w).to_string();
    // 一阵事件：0.3 秒到 3 秒之间接连来了好几件。
    for (ms, beat) in [(300, 1), (900, 2), (1500, 3), (3000, 4)] {
        assert_eq!(p.word(t0, beat, at(t0, ms), &w), first, "事件还在来，不换");
    }
    // 安静了 2 秒，这一阵完了；但这个词才停了 5 秒，没停够 12 秒：等。
    assert_eq!(p.word(t0, 4, at(t0, 5000), &w), first);
    // 停够了：换，而且不是刚才那个。
    let next = p.word(t0, 4, at(t0, 12_000), &w).to_string();
    assert_ne!(next, first);
    // 没有新事件、没到 30 秒：不换。
    assert_eq!(p.word(t0, 4, at(t0, 25_000), &w), next);
}

#[test]
fn events_that_never_stop_do_not_flicker_the_word() {
    let w = words();
    let mut p = Pulse::new(7);
    let t0 = Instant::now();
    let first = p.word(t0, 0, t0, &w).to_string();
    // 每 500 毫秒一件事，一直不安静：到 29 秒都不换（还没到 30 秒的兜底）。
    for n in 1..58u64 {
        let beat = usize::try_from(n).unwrap();
        assert_eq!(p.word(t0, beat, at(t0, n * 500), &w), first);
    }
    // 30 秒到了：兜底换一个。
    assert_ne!(p.word(t0, 60, at(t0, 30_000), &w), first);
}

#[test]
fn the_tier_follows_the_turn_and_a_new_turn_starts_over() {
    let w = words();
    let mut p = Pulse::new(7);
    let t0 = Instant::now();
    p.word(t0, 0, t0, &w);
    // 跑过 60 秒：换到下一档（停够了）。
    let late = p.word(t0, 0, at(t0, 61_000), &w).to_string();
    assert!(["久一", "久二"].contains(&late.as_str()));
    let t1 = at(t0, 70_000);
    let fresh = p.word(t1, 0, t1, &w).to_string();
    assert!(
        ["甲", "乙", "丙"].contains(&fresh.as_str()),
        "新的一轮回到第一档"
    );
}

#[test]
fn the_tier_counts_only_the_time_not_spent_waiting_on_a_person() {
    // 发版前 check（2026-11-12 项目主人）：等人确认、答题时用时不走，分档也照不算等人的那一截。
    let w = words();
    let mut p = Pulse::new(7);
    let t0 = Instant::now();
    p.word_after(t0, Duration::ZERO, 0, t0, &w);
    let ran = Duration::from_secs(20);
    let word = p.word_after(t0, ran, 0, at(t0, 61_000), &w).to_string();
    assert!(
        ["甲", "乙", "丙"].contains(&word.as_str()),
        "墙上过了 61 秒，等人等了 41 秒：还在第一档"
    );
}

#[test]
fn the_words_come_from_what_the_core_hands_back() {
    // 2026-12-12 主人：词库归核心（`status.words` 的回应、`status.words.changed` 的 `params`），回应里的 `language` 不看。
    use serde_json::json;
    let got = json!({
        "language": "zh", "dwell_ms": [12000, 20000], "quiet_ms": 2000, "idle_ms": [30000, 45000],
        "tiers": [{"after": 0, "words": ["深度求索", "思考中"]}, {"after": 30, "words": []}]
    });
    let words = Words::read(&got).expect("读得懂");
    assert_eq!(words.dwell_ms, [12_000, 20_000]);
    assert_eq!(words.tiers.len(), 2);
    assert_eq!(words.tiers[0].words, ["深度求索", "思考中"]);
    assert!(
        words.tiers[1].words.is_empty(),
        "词包都停用了的那一档是空的"
    );
    assert!(
        Words::read(&json!({"tiers": "坏的"})).is_err(),
        "写坏的不换"
    );
}

#[test]
fn no_words_means_no_word_and_no_panic() {
    // 拿不到词（旧核心、请求失败）、核心给的是空的：不写词，照旧能一直问下去。
    let t0 = Instant::now();
    let empty_tiers = Words {
        tiers: vec![Tier {
            after: 0,
            words: Vec::new(),
        }],
        ..words()
    };
    for w in [Words::default(), empty_tiers] {
        let mut p = Pulse::new(3);
        for ms in [0, 500, 13_000, 31_000, 120_000] {
            let ran = Duration::from_millis(ms);
            assert_eq!(p.word_after(t0, ran, 0, at(t0, ms), &w), "", "{w:?}");
        }
    }
}

#[test]
fn without_words_the_sweep_keeps_going_and_an_emptied_list_drops_the_word() {
    // 没有词时流光、点照样走（照 `shown` 算）：不能每一帧都当刚换上，那样一直停在一个点、亮光不动。
    let t0 = Instant::now();
    let mut p = Pulse::new(3);
    p.word(t0, 0, t0, &Words::default());
    let since = p.shown();
    p.word(t0, 0, at(t0, 1500), &Words::default());
    assert_eq!(p.shown(), since, "亮光接着扫");
    // 这一轮中间核心推来空的（词包都停用了）：刚才写着的词去掉。
    let mut p = Pulse::new(3);
    assert!(!p.word(t0, 0, t0, &words()).is_empty());
    assert_eq!(p.word(t0, 0, at(t0, 500), &Words::default()), "");
}

#[test]
fn new_words_from_the_core_are_picked_at_once() {
    // 推来新的一份（改了自定义词、换了语言）：刚才那个词不在里面了，停够了就换成新的里的。
    let t0 = Instant::now();
    let mut p = Pulse::new(5);
    let first = p.word(t0, 0, t0, &words()).to_string();
    assert!(["甲", "乙", "丙"].contains(&first.as_str()));
    let fresh = Words {
        tiers: vec![Tier {
            after: 0,
            words: vec!["新词".into()],
        }],
        ..words()
    };
    assert_eq!(p.word(t0, 0, at(t0, 12_000), &fresh), "新词");
}
