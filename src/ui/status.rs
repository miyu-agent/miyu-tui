//! 输入框上面的一块（蓝图 `tui.md`「运行状态行和排队的消息」「提示」）：回答进行中是一个词（从词库挑，`pulse.rs`）
//! 连着一到三个点（跟着流光轮换）、这一轮的用时，一起被流光扫，再是重试；下面是排队的消息；提示是浮在上面的小框。

use std::time::Instant;

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use unicode_width::UnicodeWidthStr;

use super::rows::clip;
use crate::app::{MascotState, Seen};
use crate::config::Dots;
use crate::theme;

/// 画那一行：从词库挑的词连着一到三个点、空一格接这一轮的用时，一起被流光扫（流光明暗），再写重试。
pub fn draw(frame: &mut Frame, area: Rect, seen: &Seen, mascot: &mut MascotState) {
    let transcript = &seen.talk.transcript;
    let (Some(start), Some(ran)) = (transcript.running, transcript.ran(Instant::now())) else {
        return;
    };
    // 最近那条 `!` 命令还在跑：写「运行命令」，不从词库挑（`Transcript::shell_running`）。
    let word = transcript
        .shell_running()
        .then_some(seen.config.text.shell.pulse.as_str());
    let line = pulse_line(
        (start, ran),
        seen.talk.transcript.beat(),
        seen.talk.transcript.retry.as_deref(),
        (&mut mascot.pulse, word),
        seen.config,
    );
    frame.render_widget(Paragraph::new(line), area);
}

/// 运行状态行的那一行（shellhook 也照它画，图纸 `shellhook.md`）：这一轮从 `start` 起跑、跑了 `ran`（等人确认、答题的
/// 不算，发版前 check 2026-11-12 项目主人，`transcript/waited.rs`）、出过 `beat` 件事，在重试的带着给人看的那一句。`fixed` 是
/// 不从词库挑、照写的词（`!` 命令还在跑时的「运行命令」）。词库是核心给的，没有词（空的、还没拿到）时从点写起。
pub fn pulse_line(
    (start, ran): (Instant, std::time::Duration),
    beat: usize,
    retry: Option<&str>,
    (pulse, fixed): (&mut crate::pulse::Pulse, Option<&str>),
    config: &crate::config::Config,
) -> Line<'static> {
    let now = Instant::now();
    let picked = shown_word(
        pulse.word_after(start, ran, beat, now, &config.pulse),
        crate::sheet::read(|s| s.ascii),
    );
    let word = fixed.map_or(picked, str::to_string);
    let layout = &config.layout;
    // 流光一直照原来工作区那一档的颜色，不跟着权限级别变（2026-10-17 项目主人：开放权限时整行变红不对）；照配色方案算、
    // 不写死强调色，终端配色时和模式字对得上（2026-10-14 项目主人定）。
    let base = theme::shimmer_base();
    // 换了词，亮光从头扫（`tui.md`「运行状态行和排队的消息」第 1 条）。
    let t = pulse
        .shown()
        .map_or(0.0, |s| now.saturating_duration_since(s).as_secs_f64());
    let text = pulse_text(&word, &layout.dots, (t, layout.shimmer.sweep_seconds), ran);
    let chars: Vec<char> = text.chars().collect();
    let mut spans: Vec<Span> = chars
        .iter()
        .enumerate()
        .map(|(i, c)| {
            Span::styled(
                c.to_string(),
                theme::shimmer_on(base, i, chars.len(), t, &layout.shimmer),
            )
        })
        .collect();
    // 重试那一句不扫。
    if let Some(retry) = retry {
        spans.push(Span::styled(crate::sheet::sep(), theme::dim()));
        spans.push(Span::styled(retry.to_string(), theme::warn()));
    }
    Line::from(spans)
}

/// 核心给的词画出来的样子：纯 ASCII 主题下照界面字的换法换（[`crate::ascii::plain`]，`…` 换成 `...`），别的原样。
fn shown_word(word: &str, ascii: bool) -> String {
    if ascii {
        crate::ascii::plain(word).into_owned()
    } else {
        word.to_string()
    }
}

/// 被流光扫的一整截：词连着点（[`swept`]，没写满的格子留空），空一格接这一轮的用时（2026-12-01 主人：原来用时补到词库里
/// 最宽的词后面、也不扫，词短的时候中间空出一大截）。`(t, sweep)` 同 [`swept`]。
fn pulse_text(word: &str, dots: &Dots, (t, sweep): (f64, f64), ran: std::time::Duration) -> String {
    format!(
        "{} {}",
        swept(word, dots, t, sweep),
        crate::meter::clock(ran.as_secs())
    )
}

/// 被流光扫的那一截：词后面接着点，同一道亮光一路扫过去；点的个数跟着流光轮换，一趟亮光轮一圈，
/// 没写满的格子留空，长度不变（`tui.md`「运行状态行和排队的消息」第 2 条）。`t` 是这个词换上以后过了几秒。
pub(super) fn swept(word: &str, dots: &Dots, t: f64, sweep: f64) -> String {
    let count = dots.count.max(1);
    let phase = if sweep > 0.0 {
        t.rem_euclid(sweep) / sweep
    } else {
        0.0
    };
    // 一趟分成 `count` 段，第几段就写几个点。
    let shown = ((phase * count as f64) as usize).min(count - 1) + 1;
    let gap = " ".repeat((count - shown) * dots.mark.width());
    format!("{word}{}{gap}", dots.mark.repeat(shown))
}

/// 提示：圆角细边框的小框，底边压在 `bottom` 那一行，框里的字从 `text_x` 起（和输入框里的字左对齐），
/// 左右各空一格。浮着，先把底下的格子清掉再画（`tui.md`「提示」）。字有好几行的（扩展办的斜杠命令的回执，核心 X-14
/// 下）照行数长高，一行一行各自截，宽照最宽的一行；上面放不下的只露最后几行。框占的那几行整行清掉（`row` 是主列的左右，
/// 2026-11-02 项目主人报：框左边露出时间线的转圈、右边露出被盖住的那一步，看着框错了位）。
pub fn toast(
    frame: &mut Frame,
    (text_x, row): (u16, (u16, u16)),
    bottom: u16,
    max_width: u16,
    seen: &Seen,
) {
    let Some(notice) = &seen.typing.notice else {
        return;
    };
    let room = max_width.saturating_sub(4);
    let raw: Vec<&str> = notice.text.lines().collect();
    let last = raw.len().saturating_sub(1);
    let lines: Vec<String> = raw
        .iter()
        .enumerate()
        .flat_map(|(i, line)| {
            let tail = if i == last { notice.tail.as_str() } else { "" };
            folded(line, tail, room)
        })
        .collect();
    let lines = if lines.is_empty() {
        vec![fitted("", &notice.tail, room)]
    } else {
        lines
    };
    let width = lines.iter().map(|l| l.width()).max().unwrap_or(0);
    let width = u16::try_from(width).unwrap_or(0) + 4;
    let wanted = u16::try_from(lines.len()).unwrap_or(u16::MAX);
    let Some(area) = toast_area(text_x, bottom, width, wanted, frame.area()) else {
        return;
    };
    let shown = usize::from(area.height.saturating_sub(2));
    let lines: Vec<Line> = lines[lines.len() - shown.min(lines.len())..]
        .iter()
        .map(|l| Line::raw(l.clone()))
        .collect();
    let (left, right) = row;
    let rows = Rect::new(left, area.y, right.saturating_sub(left), area.height);
    let under = rows.intersection(frame.area()).union(area);
    super::wide::cover(frame.buffer_mut(), under);
    let block = Block::bordered()
        .border_set(crate::sheet::read(|s| s.frame.toast.set()))
        .border_style(theme::notice_border(notice.good));
    let inner = Rect::new(
        area.x + 2,
        area.y + 1,
        area.width.saturating_sub(4),
        area.height.saturating_sub(2),
    )
    .intersection(area);
    frame.render_widget(block, area);
    frame.render_widget(Paragraph::new(lines), inner);
}

/// 提示框里的一行字排成几行：后面接着整个要留的 `tail` 的（`/rename` 没起成接的错）照 [`fitted`] 截原文；别的放不下就折行写全，不截
/// （2026-11-17 实测：核心命令的长回执被截成「…」，后半句看不到）。
fn folded(text: &str, tail: &str, width: u16) -> Vec<String> {
    if !tail.is_empty() || text.width() <= usize::from(width) {
        return vec![fitted(text, tail, width)];
    }
    crate::input::pieces(text, width.max(1))
        .into_iter()
        .map(|(piece, _)| piece.trim_end().to_string())
        .collect()
}

/// 提示框里写的：放得进 `width` 列的照原样；放不下的截 `text` 加 `…`，后面的 `tail` 整个留着（`/rename` 没起成接的
/// 「 · 那一次的错」）；`tail` 自己都放不下的整句截。
fn fitted(text: &str, tail: &str, width: u16) -> String {
    let room = usize::from(width);
    let tail_width = tail.width();
    if tail_width >= room {
        return clip(&format!("{text}{tail}"), width);
    }
    let rest = u16::try_from(room - tail_width).unwrap_or(width);
    format!("{}{tail}", clip(text, rest))
}

/// 提示的框放在哪：`lines` 行字加上下边框高，底边在 `bottom` 那一行；上面放不下的少露几行，一行都放不下就不画，
/// 不往下盖到输入框上（`tui.md`「窗口小的时候」第 2 条）。
fn toast_area(text_x: u16, bottom: u16, width: u16, lines: u16, screen: Rect) -> Option<Rect> {
    let above = bottom.checked_sub(screen.y)?;
    let lines = lines.max(1).min(above.checked_sub(1)?);
    if lines == 0 {
        return None;
    }
    let top = bottom - lines - 1;
    Some(Rect::new(text_x.saturating_sub(2), top, width, lines + 2).intersection(screen))
}

/// 排队的消息：一条一行，暗色的记号加这句话，放不下截掉加 `…`（`tui.md`「运行状态行和排队的消息」第 5 条）。`texts` 每条
/// 带着点不点得撤回：别处来的悬停也不亮、不写「点击撤回」（WD-2）。
pub fn queued(frame: &mut Frame, area: Rect, texts: &[(String, bool)], look: &Queued) {
    let hint_w = u16::try_from(look.hint.width() + 2).unwrap_or(u16::MAX);
    let lines: Vec<Line> = texts
        .iter()
        .take(usize::from(area.height))
        .enumerate()
        .map(|(i, (t, own))| {
            let text = format!("{}{t}", look.mark);
            if !own || look.hovered != u16::try_from(i).ok() {
                return Line::styled(clip(&text, area.width), theme::dim());
            }
            // 指针停着的那一条：字亮一档，后面暗色写「点击撤回」。
            let room = area.width.saturating_sub(hint_w);
            Line::from(vec![
                Span::styled(clip(&text, room), theme::hover()),
                Span::raw("  "),
                Span::styled(look.hint.to_string(), theme::faint()),
            ])
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), area);
}

/// 排队那几行怎么画：前面的记号、悬停时后面写的字、指针停在第几行（在这一块里算）。
pub struct Queued<'a> {
    pub mark: &'a str,
    pub hint: &'a str,
    pub hovered: Option<u16>,
}

#[cfg(test)]
mod tests {
    use ratatui::layout::Rect;

    use super::{Queued, fitted, folded, pulse_text, queued, shown_word, swept, toast_area};
    use crate::config::Config;

    #[test]
    fn the_time_follows_the_dots_instead_of_the_widest_word() {
        // 2026-12-01 主人：「时间文字没有随着前面的文字长度变换位置，而是一直留着最大字符串的宽度」。
        let config = Config::builtin().unwrap();
        let dots = &config.layout.dots;
        let sweep = config.layout.shimmer.sweep_seconds;
        let ran = std::time::Duration::from_secs(12);
        assert_eq!(
            pulse_text("思考中", dots, (0.0, sweep), ran),
            "思考中.   12s"
        );
        assert_eq!(
            pulse_text("抽丝剥茧", dots, (sweep - 0.01, sweep), ran),
            "抽丝剥茧... 12s",
            "点写满了也只空一格"
        );
    }

    #[test]
    fn no_words_from_the_core_start_the_line_at_the_dots() {
        // 2026-12-12 主人：词包都停用了、也没写自定义词（核心给的是空的），或者旧核心拿不到：不写词，前面不留空。
        let mut config = Config::builtin().unwrap();
        config.pulse = crate::pulse::Words::default();
        let mut pulse = crate::pulse::Pulse::new(1);
        let start = std::time::Instant::now();
        let ran = std::time::Duration::from_secs(12);
        let line = super::pulse_line((start, ran), 0, None, (&mut pulse, None), &config);
        let text: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
        assert_eq!(text, ".   12s");
        let retry = Some("重试 1/5：超时");
        let line = super::pulse_line((start, ran), 0, retry, (&mut pulse, None), &config);
        let text: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
        assert!(text.starts_with(".   12s"), "重试照写：{text:?}");
        assert!(text.ends_with("重试 1/5：超时"), "{text:?}");
    }

    #[test]
    fn the_cores_words_are_drawn_and_made_plain_under_the_ascii_theme() {
        let mut config = Config::builtin().unwrap();
        config.pulse = crate::pulse::Words {
            dwell_ms: [12_000, 12_000],
            quiet_ms: 2000,
            idle_ms: [30_000, 30_000],
            tiers: vec![crate::pulse::Tier {
                after: 0,
                words: vec!["容我想想…".into()],
            }],
        };
        let mut pulse = crate::pulse::Pulse::new(1);
        let start = std::time::Instant::now();
        let ran = std::time::Duration::from_secs(3);
        let line = super::pulse_line((start, ran), 0, None, (&mut pulse, None), &config);
        let text: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
        assert!(text.starts_with("容我想想…."), "核心给的词画上：{text:?}");
        // 纯 ASCII 主题：照界面字的换法换（check 13 ①）。
        assert_eq!(shown_word("容我想想…", true), "容我想想...");
        assert_eq!(shown_word("容我想想…", false), "容我想想…");
    }

    #[test]
    fn a_queued_line_from_elsewhere_never_offers_to_take_it_back() {
        // WD-2（照 LiteMiyu）：别的会话发来的排着，悬停也不写「点击撤回」。
        let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(40, 1)).unwrap();
        let texts = [("B 的话".to_string(), false)];
        let look = Queued {
            mark: "↳ ",
            hint: "点击撤回",
            hovered: Some(0),
        };
        term.draw(|f| queued(f, Rect::new(0, 0, 40, 1), &texts, &look))
            .unwrap();
        let row: String = (0..40)
            .map(|x| term.backend().buffer()[(x, 0)].symbol().to_string())
            .collect();
        assert_eq!(row.replace(' ', ""), "↳B的话");
    }

    #[test]
    fn the_queued_line_under_the_pointer_says_a_click_takes_it_back() {
        // 2026-10-22 项目主人：「不如直接点击那条消息撤回？」
        let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(40, 2)).unwrap();
        let texts = [
            ("/model fast".to_string(), true),
            ("再看看".to_string(), true),
        ];
        let look = Queued {
            mark: "↳ ",
            hint: "点击撤回",
            hovered: Some(1),
        };
        term.draw(|f| queued(f, Rect::new(0, 0, 40, 2), &texts, &look))
            .unwrap();
        let buf = term.backend().buffer();
        let row = |y| -> String {
            (0..40)
                .map(|x| buf[(x, y)].symbol().to_string())
                .collect::<String>()
                .replace(' ', "")
        };
        assert_eq!(row(0), "↳/modelfast", "没停着的不写");
        assert!(
            row(1).starts_with("↳再看看") && row(1).ends_with("点击撤回"),
            "{}",
            row(1)
        );
    }

    #[test]
    fn a_long_toast_keeps_its_tail_and_clips_the_words_before_it() {
        // 原文长了截原文，后面接的那一截整个留着（`/rename` 没起成接的错）。
        let text = "标题没有重起成功，标题保持原样，请稍后再试一次";
        let tail = " · 超时";
        let shown = fitted(text, tail, 30);
        assert!(shown.ends_with("… · 超时"), "{shown}");
        assert!(unicode_width::UnicodeWidthStr::width(shown.as_str()) <= 30);
        assert_eq!(fitted("短的", tail, 30), "短的 · 超时");
        assert_eq!(fitted("没有结尾的长长长长长长", "", 8), "没有结…");
        assert_eq!(fitted("结尾自己就放不下", tail, 6), "结尾…", "整句截");
    }

    #[test]
    fn a_long_receipt_folds_instead_of_being_clipped() {
        // 2026-11-17 实测：核心命令的长回执被截成「…」。
        let said = "已停止这个会话的循环和后台任务，排着的消息退回输入框，可以再发";
        let lines = folded(said, "", 24);
        assert!(lines.len() > 1, "{lines:?}");
        assert!(lines.iter().all(|l| !l.ends_with('…')), "{lines:?}");
        assert_eq!(
            lines.concat().replace(' ', ""),
            said.replace(' ', ""),
            "一个字都不少"
        );
        assert!(
            lines
                .iter()
                .all(|l| unicode_width::UnicodeWidthStr::width(l.as_str()) <= 24)
        );
        assert_eq!(folded("短的", "", 24), ["短的"]);
        let kept = folded(
            "标题没有重起成功，标题保持原样，请稍后再试一次",
            " · 超时",
            30,
        );
        assert_eq!(kept.len(), 1, "接着要留的尾巴的照旧截原文");
    }

    #[test]
    fn a_toast_without_three_rows_above_the_box_is_not_drawn() {
        let screen = Rect::new(0, 0, 30, 7);
        // 输入框在第 4 行起：底边压在第 3 行，框占第 1 到 3 行。
        assert_eq!(
            toast_area(5, 3, 12, 1, screen),
            Some(Rect::new(3, 1, 12, 3))
        );
        assert_eq!(
            toast_area(5, 2, 12, 1, screen),
            Some(Rect::new(3, 0, 12, 3))
        );
        // 30×7 的首页：输入框在最上面，框上面没有地方。
        assert_eq!(toast_area(5, 1, 12, 1, screen), None, "不往下盖到输入框上");
        assert_eq!(toast_area(5, 0, 12, 1, screen), None);
        // 好几行的照行数长高；上面放不下的少露几行（扩展办的斜杠命令的回执，核心 X-14 下）。
        assert_eq!(
            toast_area(5, 6, 12, 3, screen),
            Some(Rect::new(3, 2, 12, 5))
        );
        assert_eq!(
            toast_area(5, 3, 12, 4, screen),
            Some(Rect::new(3, 0, 12, 4))
        );
    }

    #[test]
    fn the_dots_are_swept_with_the_word_and_count_up_with_the_sweep() {
        let layout = Config::builtin().unwrap().layout;
        let (dots, sweep) = (&layout.dots, layout.shimmer.sweep_seconds);
        // 一趟亮光轮一圈：一个、两个、三个，再回到一个；没写满的格子留空，长度不变。
        assert_eq!(swept("思考中", dots, 0.0, sweep), "思考中.  ");
        assert_eq!(
            swept("思考中", dots, sweep / 3.0 + 0.01, sweep),
            "思考中.. "
        );
        assert_eq!(
            swept("思考中", dots, sweep * 2.0 / 3.0 + 0.01, sweep),
            "思考中..."
        );
        assert_eq!(swept("思考中", dots, sweep + 0.01, sweep), "思考中.  ");
    }
}
