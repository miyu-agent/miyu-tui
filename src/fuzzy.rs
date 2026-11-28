//! 菜单里打字筛的模糊搜索（2026-10-18 项目主人：模型列表搜不到，原来各处都是整串包含）：不分大小写；打的字照先后出现就算
//! 对上，不必挨着（`opus4` 对得上 `claude-opus-4`）；有空格的拆成几段，每段都要对上，可以落在不同的字段里（`cl op`）。
//! 越挨着、越落在词头、越靠前的分越高，照 fzf 的意思。照先后对不上的一段，还可以切成几截、每截至少两个字、各自原样出现，先后
//! 不限（2026-10-19 项目主人：`relaydeepseek` 搜得到 `relaypass/deepseek-v4.1-flash`，`deepseekrelay` 搜不到），分数比照先后
//! 对上的低。标点不算要找的字（2026-11-10 项目主人：搜 `opus5.5` 找不到 `claude-opus-5-5`；同 im I-191、网页 W-1142）：打的字只留
//! 字母、数字（照 Unicode，汉字算），只有标点的一段不算；字段里的标点照旧算词头，两个对上的字中间只隔着标点的不扣分，也不当
//! 挨着加分（`f-l-a-s-h` 不该比 `flash` 排前）。
//!
//! 花的工夫有上限（2026-11-28 审计第一批第 6 条、第三批 MT-35）：列表开着时每帧、每个键都排一遍，原来粘进一段长的、不带空格
//! 的字（一段中文）切截那一步照字数的平方走，每个键卡几秒到几分钟；长字段（几十 kB 的日志）里首字出现几百次的，每个起头都
//! 往后找到底。现在打的字只拿前 [`QUERY_MOST`] 个字算，长过 [`PIECE_MOST`] 个字的一段不切截（照先后对不上就是对不上），
//! 一段在一个字段里照先后找的工夫和字段长度成正比（[`term_match`]）。

/// 一个字不分大小写时当成哪个字：小写的头一个字。打的字和字段都照它折，一个字对一个字（`İ` 的小写是 `i` 加附加点两个字，
/// 原来打的字照全折、字段只取头一个，打 `İ` 找不到它自己，审计 #085）。
fn fold(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

/// 打的字照空格拆成的几段，每段只留字母、数字（标点不当要找的字：`opus5.5` 照 `opus55` 找）；只有标点的一段不算，全是空白、
/// 标点的是空的（什么都对得上）。
/// 只拿前 [`QUERY_MOST`] 个字母、数字（粘进来的长段，后面的不算）。
fn terms(query: &str) -> Vec<Vec<char>> {
    let mut left = QUERY_MOST;
    let mut out = Vec::new();
    for t in query.split_whitespace() {
        if left == 0 {
            break;
        }
        let term: Vec<char> = t
            .chars()
            .filter(|c| c.is_alphanumeric())
            .map(fold)
            .take(left)
            .collect();
        left -= term.len();
        if !term.is_empty() {
            out.push(term);
        }
    }
    out
}

/// 打的字最多拿前几个字母、数字来算：几百个字已经只对得上要找的那一条，粘进来的几千字后面的不算。
const QUERY_MOST: usize = 256;

/// 一个字段，搜的时候要的几份：原样的字、折过大小写的字、每个字以前有几个字母数字。
struct Field {
    /// 原样的字（判词头）。
    text: Vec<char>,
    /// 折过大小写的字（照它找）。
    lower: Vec<char>,
    /// 第 `i` 个字以前有几个字母、数字（多一格）：两个对上的字中间隔了几个照它减，不再一个个数。
    alnum: Vec<usize>,
}

impl Field {
    fn new(field: &str) -> Field {
        let text: Vec<char> = field.chars().collect();
        let lower = text.iter().copied().map(fold).collect();
        let mut alnum = Vec::with_capacity(text.len() + 1);
        alnum.push(0);
        for c in &text {
            alnum.push(alnum[alnum.len() - 1] + usize::from(c.is_alphanumeric()));
        }
        Field { text, lower, alnum }
    }
}

/// `c` 是不是一个词的开头：最前面，或者前一个是分隔的符号、从小写到大写、从中文到别的。
fn boundary(prev: Option<char>, c: char) -> bool {
    match prev {
        None => true,
        Some(p) => {
            matches!(
                p,
                ' ' | '-' | '_' | '/' | '.' | ':' | '·' | '(' | '[' | '@' | '#'
            ) || (p.is_lowercase() && c.is_uppercase())
                || (p.is_ascii() != c.is_ascii())
        }
    }
}

/// 一段在一个字段里的分：对不上是 `None`。
fn term_score(term: &[char], field: &Field) -> Option<i64> {
    term_match(term, field).map(|(score, _)| score)
}

/// 一段在一个字段里的分和对上的那几个字（第几个字）：从每一个能起头的地方往后贪心地找，取最好的（同分取靠前的）。
///
/// 起头越晚，找到的每个字只会越靠后。上一个起头找到的第 `j` 个字还不在这一回找到的地方前面的话，这一回找到的就是它（它是
/// 上一回往后头一个这样的字，这一回往后也没有更早的），后面的几个字也都一样，分照上一回的接上，不再往后找；所以对同一个
/// 字，各个起头往后找过的地方不重叠，找一段的工夫是字段长度乘这一段的字数，不是乘起头的个数（2026-11-28 审计第三批 MT-35：
/// 50 kB 的日志里 `f` 出现几百次、`x` 只在最后一行，查 `fix` 每个 `f` 都找到底）。
fn term_match(term: &[char], field: &Field) -> Option<(i64, Vec<usize>)> {
    let Field { text, lower, alnum } = field;
    let first = *term.first()?;
    let mut best: Option<(i64, Vec<usize>)> = None;
    // 上一个起头找到的每个字在哪，到这个字为止的分（不算起头晚了扣的）。
    let mut prev: Vec<usize> = Vec::new();
    let mut prev_sums: Vec<i64> = Vec::new();
    for start in (0..lower.len()).filter(|&i| lower[i] == first) {
        let mut hits = Vec::with_capacity(term.len());
        let mut sums = Vec::with_capacity(term.len());
        let mut score = 0i64;
        let mut at = start;
        for (j, &want) in term.iter().enumerate() {
            let same = prev.get(j).copied().filter(|&p| j > 0 && at <= p);
            let found = match same {
                Some(p) => p,
                None => {
                    let found = (at..lower.len()).find(|&i| lower[i] == want);
                    #[cfg(test)]
                    test_support::count_steps(found.map_or(lower.len(), |f| f + 1) - at);
                    match found {
                        Some(f) => f,
                        // 这个起头往后找不齐，更晚的起头也找不齐。
                        None => return best,
                    }
                }
            };
            score += 1;
            if boundary(found.checked_sub(1).map(|i| text[i]), text[found]) {
                score += 8;
            }
            // 挨着的加分；中间只隔着标点的不扣分（`55` 对 `5-5`），隔着字母、数字的照隔了几个扣分
            match hits.last() {
                Some(&l) if found == l + 1 => score += 12,
                Some(&l) => {
                    let gap = alnum[found] - alnum[l + 1];
                    score -= i64::try_from(gap).unwrap_or(i64::MAX).min(8);
                }
                None => {}
            }
            hits.push(found);
            sums.push(score);
            if same.is_some() {
                // 从这个字起和上一回一样：后面的分、位置照上一回的接上。
                let shift = score - prev_sums[j];
                hits.extend_from_slice(&prev[j + 1..]);
                sums.extend(prev_sums[j + 1..].iter().map(|s| s + shift));
                score = sums[sums.len() - 1];
                break;
            }
            at = found + 1;
        }
        // 越靠前越好：起头每晚一格扣一点，最多扣 10。
        let total = score - i64::try_from(start).unwrap_or(i64::MAX).min(10);
        if best.as_ref().is_none_or(|(b, _)| total > *b) {
            best = Some((total, hits.clone()));
        }
        prev = hits;
        prev_sums = sums;
    }
    best
}

/// `query` 在 `field` 这一个字段里对上的字（第几个字，从小到大）：列表里把它们换个颜色（2026-10-23 项目主人：「搜索匹配到
/// 的文字我希望颜色能不一样」）。照先后对上的照那几个字；切成几截才对上的照每截原样出现的那一处。
pub fn marks(query: &str, field: &str) -> Vec<usize> {
    let field = Field::new(field);
    let mut out = Vec::new();
    for term in terms(query) {
        match term_match(&term, &field) {
            Some((_, hits)) => out.extend(hits),
            None => out.extend(piece_marks(&term, &field.lower)),
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// 切开对上的一段：从前往后取最长的、原样出现在这个字段里的一截（至少 [`PIECE`] 个字），标上它出现的地方。
fn piece_marks(term: &[char], lower: &[char]) -> Vec<usize> {
    let mut out = Vec::new();
    if term.len() > PIECE_MOST {
        return out;
    }
    let mut from = 0;
    while from + PIECE <= term.len() {
        let found = (from + PIECE..=term.len()).rev().find_map(|to| {
            let part = &term[from..to];
            lower
                .windows(part.len())
                .position(|w| w == part)
                .map(|at| (to, at))
        });
        match found {
            Some((to, at)) => {
                out.extend(at..at + (to - from));
                from = to;
            }
            None => from += 1,
        }
    }
    out
}

/// `query` 和这几个字段的分：每一段取它最对得上的那个字段，加起来；有一段哪个字段都对不上是 `None`。空的 `query` 是 0。
pub fn score<'a>(query: &str, fields: impl IntoIterator<Item = &'a str>) -> Option<i64> {
    let fields: Vec<Field> = fields.into_iter().map(Field::new).collect();
    terms(query).iter().try_fold(0i64, |sum, term| {
        let best = fields
            .iter()
            .filter_map(|field| term_score(term, field))
            .max()
            .or_else(|| pieces(term, &fields))?;
        Some(sum + best)
    })
}

/// 切开的一截至少几个字：一个字的不算，不然随便几个字母乱序都对得上。
const PIECE: usize = 2;
/// 每多切一刀扣的分：切开的总排在照先后对上的后面。
const SPLIT: i64 = 20;
/// 长过几个字的一段不切截（2026-11-28 审计第一批第 6 条）：切截是给 `relaydeepseek` 这样打几个词连在一起的，粘进来的长段照先后
/// 对不上就是对不上；不限的话切法照字数的平方涨，一段两千字的中文每个键要几秒。
const PIECE_MOST: usize = 32;

/// 一段照先后对不上时：切成几截，每截至少 [`PIECE`] 个字、原样出现在某个字段里（先后不限），交回切法里分最高的；切不成、
/// 这一段长过 [`PIECE_MOST`] 个字的是 `None`。
fn pieces(term: &[char], fields: &[Field]) -> Option<i64> {
    if term.len() > PIECE_MOST {
        return None;
    }
    let piece = |from: usize, to: usize| -> Option<i64> {
        #[cfg(test)]
        test_support::count_piece();
        let part = &term[from..to];
        fields
            .iter()
            .filter(|f| f.lower.windows(part.len()).any(|w| w == part))
            .filter_map(|f| term_score(part, f))
            .max()
    };
    // best[i]：前 i 个字切好的最高分。从前往后接：前 `from` 个字切得好的，往后接一截；一截哪里都没有，再长也没有。
    let mut best: Vec<Option<i64>> = vec![None; term.len() + 1];
    best[0] = Some(0);
    for from in 0..term.len() {
        let Some(before) = best[from] else {
            continue;
        };
        for (to, slot) in best.iter_mut().enumerate().skip(from + PIECE) {
            let Some(got) = piece(from, to) else {
                break;
            };
            let total = before + got - SPLIT;
            *slot = Some(slot.map_or(total, |b| b.max(total)));
        }
    }
    best[term.len()]
}

/// 筛并排：对不上的拿掉，照分数从高到低，同分的照原来的先后。空的 `query` 原样交回。
pub fn rank<'a, T>(query: &str, items: Vec<T>, fields: impl Fn(&T) -> Vec<&'a str>) -> Vec<T>
where
    T: 'a,
{
    if query.trim().is_empty() {
        return items;
    }
    let mut scored: Vec<(i64, usize, T)> = items
        .into_iter()
        .enumerate()
        .filter_map(|(i, item)| score(query, fields(&item)).map(|s| (s, i, item)))
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    scored.into_iter().map(|(_, _, item)| item).collect()
}

/// 对不对得上（分组的列表只筛不排时用）。
pub fn hit<'a>(query: &str, fields: impl IntoIterator<Item = &'a str>) -> bool {
    score(query, fields).is_some()
}

#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
