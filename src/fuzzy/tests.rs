//! 模糊搜索：照先后、不必挨着、不分大小写、空格分段，越挨着、越在词头越靠前。

use super::{hit, rank, score};

#[test]
fn letters_in_order_match_even_with_gaps_and_any_case() {
    assert!(hit("opus4", ["anthropic/claude-opus-4"]), "不必挨着");
    assert!(hit("OPUS", ["claude-opus-4"]), "不分大小写");
    assert!(hit("dsflash", ["deepseek-v4.1-flash"]));
    assert!(!hit("4opus", ["claude-opus-4"]), "照先后");
    assert!(hit("", ["什么都行"]), "空的什么都对得上");
}

#[test]
fn spaced_terms_must_all_match_and_may_land_in_different_fields() {
    assert!(hit("cl op", ["claude-opus-4"]));
    assert!(hit(
        "opus anthropic",
        ["Claude Opus 4", "anthropic/claude-opus-4"]
    ));
    assert!(!hit("opus gemini", ["claude-opus-4"]), "每段都要对上");
}

#[test]
fn chinese_matches_character_by_character() {
    assert!(hit("英伟达崩溃", ["英伟达驱动崩溃搜索"]));
    assert!(
        hit("崩溃英伟达", ["英伟达驱动崩溃搜索"]),
        "整截出现的先后不限（2026-10-19）"
    );
}

#[test]
fn closer_and_word_start_matches_rank_first_and_ties_keep_their_order() {
    let all = vec![
        "openai/gpt-4o",
        "anthropic/claude-opus-4",
        "opus-mini",
        "deepseek/opus",
    ];
    let got = rank("opus", all, |s| vec![*s]);
    assert_eq!(got[0], "opus-mini", "开头就是");
    assert!(
        !got.contains(&"openai/gpt-4o"),
        "o、p、u、s 照先后对不上的拿掉"
    );
    let got = rank("", vec!["b", "a"], |s| vec![*s]);
    assert_eq!(got, ["b", "a"], "空的原样");
    assert!(
        score("flash", ["deepseek-v4.1-flash"]) > score("flash", ["f-l-a-s-h"]),
        "挨着的比散着的分高"
    );
}

#[test]
fn whole_pieces_match_in_any_order_but_rank_after_ordered_matches() {
    // 2026-10-19 项目主人：`relaydeepseek` 搜得到，`deepseekrelay` 搜不到。
    let model = "relaypass/deepseek-v4.1-flash";
    assert!(hit("deepseekrelay", [model]));
    assert!(hit("flashrelay", [model]));
    assert!(
        score("relaydeepseek", [model]) > score("deepseekrelay", [model]),
        "照先后对上的分高"
    );
    assert!(!hit("deepseekrelay", ["deepseek-v4.1-flash"]), "每截都要有");
    assert!(!hit("kees", ["deepseek"]), "一个字一个字乱序的不算");
    let ranked = rank("deepseekrelay", vec!["deepseek-v4.1-flash", model], |s| {
        vec![*s]
    });
    assert_eq!(ranked, [model]);
}

#[test]
fn marks_point_at_the_matched_letters_in_each_field() {
    use super::marks;
    // 照先后对上：`open` 落在 `opencode-zen/test` 开头四个字。
    assert_eq!(marks("open", "opencode-zen/test"), [0, 1, 2, 3]);
    // 两段各自对上，可以落在不同的地方。
    assert_eq!(marks("cl op", "Claude Opus 5.5"), [0, 1, 7, 8]);
    // 这个字段对不上的段不标。
    assert!(marks("zzz", "Claude").is_empty());
    // 切成几截才对上的：每截原样出现的那一处。
    assert_eq!(
        marks("relaydeepseek", "relaypass/deepseek-v4"),
        [0, 1, 2, 3, 4, 10, 11, 12, 13, 14, 15, 16, 17]
    );
    assert!(marks("", "anything").is_empty());
}

#[test]
fn punctuation_in_what_is_typed_is_skipped() {
    // 2026-11-10 项目主人：搜 `opus5.5` 找不到 `claude-opus-5-5`（同 im I-191、网页 W-1142）。
    let model = "claude-opus-5-5";
    for typed in ["opus5.5", "OPUS 5-5", "opus55", "opus-5.5"] {
        assert!(hit(typed, [model]), "{typed}");
    }
    assert!(hit("- .", ["anything"]), "只有标点的一段不算");
    assert!(!hit("opus5.6", [model]), "字母、数字照旧要对上");
    // 只隔着标点的不扣分：比隔着字母的分高，比字段里本来挨着的低（`f-l-a-s-h` 不排到 `flash` 前面）。
    assert!(score("55", ["x5-5"]) > score("55", ["x5a5"]));
    assert!(score("flash", ["deepseek-v4.1-flash"]) > score("flash", ["f-l-a-s-h"]));
}

#[test]
fn marks_skip_punctuation_and_word_starts_still_count() {
    use super::marks;
    // `opus5.5` 标在 o、p、u、s 和两个 5 上，不标横线。
    assert_eq!(marks("opus5.5", "claude-opus-5-5"), [7, 8, 9, 10, 12, 14]);
    // 词头分照旧：横线后面的 5 算词头，`claude-opus-5-5` 排在字母挤在一起、没有词头的前面。
    let ranked = rank("opus55", vec!["xopusx55y", "claude-opus-5-5"], |s| vec![*s]);
    assert_eq!(ranked[0], "claude-opus-5-5", "落在词头的排前面");
}

#[test]
fn a_letter_whose_lowercase_is_two_letters_still_finds_itself() {
    // `İ` 的小写是 `i` 加一个附加点两个字：打的字和字段原来各照各的折法，打 `İ` 找不到 `İstanbul`（审计 #085）。
    use super::marks;
    assert!(hit("İ", ["İstanbul"]), "打的字照原样");
    assert!(hit("İst", ["istanbul"]));
    assert!(hit("ist", ["İstanbul"]));
    assert_eq!(marks("İs", "İstanbul"), [0, 1]);
}

/// 一段两百多字的中文（没有空格），输入历史里常见的那种长话。
const PASSAGE: &str = "今天下午我们把登录模块的错误处理重新梳理了一遍发现在网络断开的时候客户端会一直重试而且没有退避\
所以服务器那边的日志里堆满了同一个请求的记录接下来要做的是给重试加上指数退避并且在界面上告诉用户现在连不上\
另外数据库连接池的上限也偏小高峰期经常排队等连接我打算先把上限调到原来的两倍再观察一周看看延迟有没有下降\
最后别忘了把这些改动写进发布说明里面顺便提醒测试的同事重点看一下断线重连和高峰期这两个场景谢谢大家辛苦了";

/// 打 `PASSAGE` 前 `m` 个字的后半截接前半截（照先后对不上，要切开）：交回切截时试了几截。
fn pieces_tried(m: usize) -> usize {
    let chars: Vec<char> = PASSAGE.chars().collect();
    let head: String = chars[..m / 2].iter().collect();
    let tail: String = chars[m / 2..m].iter().collect();
    super::test_support::take_counts();
    hit(&format!("{tail}{head}"), [PASSAGE]);
    super::test_support::take_counts().1
}

#[test]
fn a_long_pasted_term_is_not_cut_into_pieces_at_quadratic_cost() {
    // 2026-11-28 审计第一批第 6 条：Ctrl+R 的输入历史里粘进一段长的、不带空格的字（一句中文本来就没有空格）。照先后对不上
    // 的一段交给切截：每个终点、每个起点都试一截，每截在字段里整段找一遍，试的截数照字数的平方涨；列表开着时每帧、每个键
    // 都排一遍，两千字每个键要几秒。
    let short = pieces_tried(60);
    let long = pieces_tried(120);
    assert!(
        long <= 2 * short + 200,
        "打的字从 60 个翻到 120 个，试的截数从 {short} 涨到 {long}（平方）"
    );
}

#[test]
fn short_pieces_still_match_and_a_long_paste_still_finds_itself() {
    let chars: Vec<char> = PASSAGE.chars().collect();
    let head: String = chars[..10].iter().collect();
    let tail: String = chars[10..20].iter().collect();
    assert!(hit(&format!("{tail}{head}"), [PASSAGE]), "短的照旧切截");
    assert!(hit(PASSAGE, [PASSAGE]), "整段粘进来照先后对得上");
    let swapped: String = chars[chars.len() / 2..]
        .iter()
        .chain(&chars[..chars.len() / 2])
        .collect();
    assert!(!hit(&swapped, [PASSAGE]), "长段照先后对不上就是对不上");
    // 只拿前 256 个字算：后面接什么都不影响。
    let long = format!("{}{}", PASSAGE.repeat(2), "后面再粘一大段".repeat(500));
    assert_eq!(
        score(&long, [&*PASSAGE.repeat(2)]),
        score(&PASSAGE.repeat(2), [&*PASSAGE.repeat(2)])
    );
}

#[test]
fn one_long_field_is_not_rescanned_from_every_first_letter() {
    // 2026-11-28 审计第三批 MT-35：一段 20 kB 的构建日志（很多 f 和 i），`x` 只在最后一行。查 `fix` 时从每一个 `f` 起头都往后
    // 找到最后一行（找到了也不停，要挑最高分），是 f 的个数乘长度。
    let mut log = String::new();
    while log.len() < 20_000 {
        log.push_str("编译 file 失败 info: 重试 if 再说\n");
    }
    log.push_str("最后一行：exit 修好了 fix\n");
    let len = log.chars().count();
    super::test_support::take_counts();
    assert!(hit("fix", [log.as_str()]));
    let (steps, _) = super::test_support::take_counts();
    assert!(
        steps <= 4 * len,
        "一个 {len} 字的字段，往后找字找了 {steps} 步（{} 倍）",
        steps / len
    );
    assert_eq!(super::marks("fix", &log).len(), 3, "标在挨着的 fix 上");
}

/// 原来的照先后找（每个起头都往后找到底）：新的找法分数、标的字要和它一模一样。
fn reference(term: &[char], text: &[char], lower: &[char]) -> Option<(i64, Vec<usize>)> {
    let first = *term.first()?;
    let mut best: Option<(i64, Vec<usize>)> = None;
    for start in (0..lower.len()).filter(|&i| lower[i] == first) {
        let (mut at, mut score, mut last, mut hits) = (start, 0i64, None::<usize>, Vec::new());
        for &want in term {
            let Some(found) = (at..lower.len()).find(|&i| lower[i] == want) else {
                return best;
            };
            score += 1;
            if super::boundary(found.checked_sub(1).map(|i| text[i]), text[found]) {
                score += 8;
            }
            match last {
                Some(l) if found == l + 1 => score += 12,
                Some(l) => {
                    let gap = text[l + 1..found]
                        .iter()
                        .filter(|c| c.is_alphanumeric())
                        .count();
                    score -= i64::try_from(gap).unwrap().min(8);
                }
                None => {}
            }
            last = Some(found);
            hits.push(found);
            at = found + 1;
        }
        score -= i64::try_from(start).unwrap().min(10);
        if best.as_ref().is_none_or(|(b, _)| score > *b) {
            best = Some((score, hits));
        }
    }
    best
}

#[test]
fn the_linear_search_scores_exactly_like_the_old_one() {
    // 几千对随机的字（字母大小写、数字、标点、汉字混着），新旧两种找法交回的分和标的字一样。
    let alphabet: Vec<char> = "aabbcAB12-_/ .中文".chars().collect();
    let mut seed = 0x2545_f491_u64;
    let mut pick = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        usize::try_from(seed % u64::try_from(n).unwrap()).unwrap()
    };
    for _ in 0..4000 {
        let field: String = (0..pick(40))
            .map(|_| alphabet[pick(alphabet.len())])
            .collect();
        let term: Vec<char> = (0..1 + pick(5))
            .map(|_| super::fold(alphabet[pick(alphabet.len())]))
            .filter(|c| c.is_alphanumeric())
            .collect();
        let f = super::Field::new(&field);
        assert_eq!(
            super::term_match(&term, &f),
            reference(&term, &f.text, &f.lower),
            "{term:?} 在 {field:?} 里"
        );
    }
}

#[test]
#[ignore = "量尺：cargo test --bin miyu-tui fuzzy::tests::measure -- --ignored --nocapture"]
fn measure_a_long_query_over_a_thousand_entries() {
    // 一千条、每条约一百字的输入历史，打的字是四千个不带空格的随机小写字母、一段四千字的中文，排一遍用多久。
    let mut seed = 7u64;
    let mut letter = || {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        char::from(b'a' + u8::try_from((seed >> 33) % 26).unwrap())
    };
    let history: Vec<String> = (0..1000)
        .map(|_| (0..100).map(|_| letter()).collect())
        .collect();
    let letters: String = (0..4000).map(|_| letter()).collect();
    let chinese: String = PASSAGE.chars().cycle().take(4000).collect();
    for (what, query) in [("字母", &letters), ("中文", &chinese)] {
        let start = std::time::Instant::now();
        let got = rank(query, history.iter().collect(), |s| vec![s.as_str()]);
        eprintln!(
            "1000 条、4000 个{what}：一次排序 {:?}，对上 {} 条",
            start.elapsed(),
            got.len()
        );
    }
}
