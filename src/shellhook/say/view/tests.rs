use super::{Media, Scope, View};
use crate::config::Config;
use crate::human::Human;
use crate::shellhook::say::printed::Printed;
use crate::transcript::{Entry, JobMark, Kind, Segment, Step, StepKind, Transcript};

fn said(transcript: &mut Transcript, kind: Kind, turn: Option<u64>, text: &str) {
    let id = transcript.entries.len() as u64 + 1;
    let mut entry = Entry::new(id, kind, text.into());
    entry.turn = turn;
    transcript.entries.push(entry);
}

fn plain(scope: Scope, transcript: &Transcript) -> String {
    with_view(|view| {
        view.rows_held(transcript, scope, true)
            .0
            .iter()
            .map(|r| r.plain())
            .collect::<Vec<_>>()
            .join("\n")
    })
}

/// 内置配置、80×40 的一个 [`View`]。
fn with_view<T>(f: impl FnOnce(&View) -> T) -> T {
    let config = Config::builtin().unwrap();
    let human = Human::default();
    let media = Media::new(&config);
    let board = crate::jobs::Board::default();
    let view = View {
        config: &config,
        human: &human,
        media: &media,
        board: &board,
        width: 80,
        height: 40,
        frame: 0,
        speaker: crate::ui::voice_rows::Speaker::default(),
    };
    f(&view)
}

#[test]
fn only_the_turns_asked_for_are_laid_out() {
    // 后台回报接上叫醒她的那一轮：后面你说话开的那一轮不印（2026-10-20 验收：bash 里印了两遍）。
    let mut transcript = Transcript::default();
    said(&mut transcript, Kind::Reply, Some(5), "叫醒的那一轮");
    transcript.job(JobMark::Done, "任务结束的那一行".into(), String::new());
    said(&mut transcript, Kind::User, None, "进度如何了");
    said(&mut transcript, Kind::Reply, Some(9), "你说话开的那一轮");
    let woken = plain(Scope::Turns(vec![5]), &transcript);
    assert!(woken.contains("叫醒的那一轮"));
    assert!(woken.contains("任务结束的那一行"), "不带回合号的照样排");
    assert!(!woken.contains("你说话开的那一轮"));
    let both = plain(Scope::Turns(vec![5, 9]), &transcript);
    assert!(both.contains("你说话开的那一轮"));
    assert!(plain(Scope::Turns(Vec::new()), &transcript).is_empty());
}

#[test]
fn lines_from_an_unsettled_timeline_on_are_held_back_from_the_scrollback() {
    // 「怎么印」第 2 条：没收好的时间线还会收成一行，它和它下面的不能先印进终端的滚动历史。
    let config = Config::builtin().unwrap();
    let human = Human::default();
    let media = Media::new(&config);
    let board = crate::jobs::Board::default();
    let view = View {
        config: &config,
        human: &human,
        media: &media,
        board: &board,
        width: 80,
        height: 40,
        frame: 0,
        speaker: crate::ui::voice_rows::Speaker::default(),
    };
    let mut transcript = Transcript::default();
    said(&mut transcript, Kind::Reply, Some(5), "前面那段");
    let mut steps = Entry::new(9, Kind::Steps, String::new());
    steps.turn = Some(5);
    let mut segment = Segment::new();
    segment.steps.push(Step::new(StepKind::Thought {
        text: "想一想".into(),
    }));
    steps.segment = Some(segment);
    transcript.entries.push(steps);
    said(&mut transcript, Kind::Reply, Some(5), "后面那段");
    let text = |lines: &[Printed]| {
        lines
            .iter()
            .map(|l| {
                l.line
                    .spans
                    .iter()
                    .map(|s| s.content.as_ref())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let (lines, held) = view.lines_held(&transcript, Scope::Turns(vec![5]), false);
    assert!(text(&lines[..held]).contains("前面那段"));
    assert!(!text(&lines[..held]).contains("后面那段"));
    assert!(text(&lines).contains("后面那段"));
    if let Some(segment) = &mut transcript.entries[1].segment {
        segment.finish_at(std::time::Instant::now());
    }
    let (lines, held) = view.lines_held(&transcript, Scope::Turns(vec![5]), false);
    assert_eq!(held, lines.len(), "收好了的都定下来了");
}

#[test]
fn lines_fit_the_terminal_width_with_the_slot_in_front() {
    // 排期第 32 条（2026-11-03 项目主人附图）：每行前面有两格槽，正文照终端宽排会多出两列，画出来被切掉（表格右框线没了）。
    let config = Config::builtin().unwrap();
    let human = Human::default();
    let media = Media::new(&config);
    let board = crate::jobs::Board::default();
    let view = View {
        config: &config,
        human: &human,
        media: &media,
        board: &board,
        width: 40,
        height: 40,
        frame: 0,
        speaker: crate::ui::voice_rows::Speaker::default(),
    };
    let mut transcript = Transcript::default();
    said(
        &mut transcript,
        Kind::Reply,
        Some(5),
        "这一段话比终端宽很多很多，要照终端的宽折行，行尾一个字都不能被切掉才对。\n\n\
         | 项 | 甲 | 乙 |\n|---|---|---|\n| 平台 | 仅 Apple Silicon，作者说自己没测过 | Mac/Win/Linux，纯 Rust |",
    );
    let lines = view.lines(&transcript, Scope::Turns(vec![5]), false);
    for line in &lines {
        assert!(line.line.width() <= 40, "超出终端宽：{line:?}");
    }
    let text: Vec<String> = lines
        .iter()
        .map(|l| l.line.spans.iter().map(|s| s.content.as_ref()).collect())
        .collect();
    assert!(
        text.iter().any(|l| l.trim_end().ends_with('┐')),
        "表格右上角在：\n{}",
        text.join("\n")
    );
}

#[test]
fn settled_lines_never_end_with_the_spinner() {
    // `/loop 10m 看一眼`：核心回执的同一刻开了第一次那一轮（不是这句话开的，不跟），回执印完收工；原来定下来的那几行末尾
    // 还接着「等第一个字」的转圈，留在提示符上面擦不掉（2026-11-18 截图 loop-2-loop-started）。
    let config = Config::builtin().unwrap();
    let human = Human::default();
    let media = Media::new(&config);
    let board = crate::jobs::Board::default();
    let view = View {
        config: &config,
        human: &human,
        media: &media,
        board: &board,
        width: 80,
        height: 40,
        frame: 0,
        speaker: crate::ui::voice_rows::Speaker::default(),
    };
    let mut transcript = Transcript::default();
    transcript.update(
        crate::core::Update::Push(crate::core::Push::TurnStarted(7, Some(3))),
        &config.text,
    );
    transcript.note(Kind::Note, "已开始循环：每 10m · 看一眼".into());
    assert!(transcript.waiting(), "那一轮在跑、还没出字");
    let text = |lines: Vec<Printed>| {
        lines
            .iter()
            .map(|l| {
                l.line
                    .spans
                    .iter()
                    .map(|s| s.content.as_ref())
                    .collect::<String>()
            })
            .filter(|l| !l.trim().is_empty())
            .collect::<Vec<_>>()
    };
    let settled = text(view.lines(&transcript, Scope::All, false));
    assert_eq!(settled.len(), 1, "只有回执那一句：{settled:?}");
    assert!(settled[0].contains("已开始循环"), "{settled:?}");
    // 活动区照旧转着（还在等的时候看得出在等）。
    let (live, _) = view.lines_held(&transcript, Scope::All, false);
    assert_eq!(text(live).len(), 2, "活动区末尾转着");
}

/// 2026-12-04 主人：思考设成展开，shell 里展开的思考左边没有线、上下空着（终端界面有底色所以没事）。铺底色的行左边画竖线，
/// 只为底色垫的空行不要。
#[test]
fn an_opened_thought_keeps_the_rail_in_the_shell() {
    let mut config = Config::builtin().unwrap();
    config.timeline.expand.thought = true;
    // 做完不收成一行：截图里是展开着的一段
    config.timeline.fold = false;
    let human = Human::default();
    let media = Media::new(&config);
    let board = crate::jobs::Board::default();
    let view = View {
        config: &config,
        human: &human,
        media: &media,
        board: &board,
        width: 80,
        height: 40,
        frame: 0,
        speaker: crate::ui::voice_rows::Speaker::default(),
    };
    let mut transcript = Transcript::default();
    let mut steps = Entry::new(9, Kind::Steps, String::new());
    steps.turn = Some(5);
    let mut segment = Segment::new();
    for text in ["第一段思考\n\n第一段第二节", "第二段思考"] {
        segment
            .steps
            .push(Step::new(StepKind::Thought { text: text.into() }));
    }
    segment.finish_at(std::time::Instant::now());
    steps.segment = Some(segment);
    transcript.entries.push(steps);
    let lines: Vec<String> = view
        .rows_held(&transcript, Scope::Turns(vec![5]), true)
        .0
        .iter()
        .map(|r| {
            r.line
                .spans
                .iter()
                .map(|s| s.content.as_ref())
                .collect::<String>()
        })
        .collect();
    let rail = &config.timeline.line;
    // 竖线和步与步之间那一行的竖线同一列
    let column = lines
        .iter()
        .find(|l| l.trim() == rail.as_str())
        .and_then(|l| l.find(rail.as_str()))
        .unwrap();
    for text in ["第一段思考", "第二段思考"] {
        let line = lines.iter().find(|l| l.contains(text)).unwrap();
        assert_eq!(
            line.find(rail.as_str()),
            Some(column),
            "左边有竖线、和步与步之间的同一列：{lines:#?}"
        );
    }
    // 段落之间的空行留着、带竖线（同预览，2026-12-04 同 lite2 对齐）。
    let first = lines.iter().position(|l| l.contains("第一段思考")).unwrap();
    assert_eq!(lines[first + 1].trim(), rail.as_str(), "{lines:#?}");
    assert!(lines[first + 2].contains("第一段第二节"), "{lines:#?}");
    let header = lines.iter().find(|l| l.contains("已思考")).unwrap();
    assert!(
        !header.contains(rail.as_str()),
        "标题行有图标，不画竖线：{header:?}"
    );
    assert!(
        !lines.iter().any(|l| l.trim().is_empty()),
        "只为底色垫的空行不要：{lines:#?}"
    );
}

/// 2026-12-04 主人：shell 里印进终端的字点不了，`[标题](地址)` 只写标题以后地址也看不到了（W-1318 定的是 shellhook 保留地址）。
/// shell 里照原文接 ` <地址>`，只有地址的写一次；终端界面照旧只写标题（`markdown/tests.rs`）。
#[test]
fn links_printed_in_the_shell_keep_their_address() {
    let mut transcript = Transcript::default();
    said(
        &mut transcript,
        Kind::Reply,
        Some(5),
        "见 [Miyu 仓库](https://example.com/miyu)，或者 <https://example.com/doc>。",
    );
    let text = plain(Scope::Turns(vec![5]), &transcript);
    assert!(
        text.contains("见 Miyu 仓库 <https://example.com/miyu>，"),
        "{text}"
    );
    assert_eq!(
        text.matches("https://example.com/doc").count(),
        1,
        "只有地址的写一次：{text}"
    );
    // 印的时候链接那几格包 OSC 8（`paint.rs`）：标题一截、后面接的地址一截，尖括号不包。
    let lines = with_view(|view| view.lines(&transcript, Scope::Turns(vec![5]), false));
    let line = lines
        .iter()
        .find(|p| !p.links.is_empty())
        .expect("回答那一行带链接");
    let cells: String = line
        .line
        .spans
        .iter()
        .flat_map(|s| s.content.chars())
        .collect();
    let col = |text: &str| {
        let at = cells.find(text).unwrap();
        u16::try_from(unicode_width::UnicodeWidthStr::width(&cells[..at])).unwrap()
    };
    let url = "https://example.com/miyu";
    let (title, address) = (col("Miyu 仓库"), col(url));
    let ours: Vec<(u16, u16)> = line
        .links
        .iter()
        .filter(|(_, _, u)| u == url)
        .map(|(from, to, _)| (*from, *to))
        .collect();
    assert_eq!(
        ours,
        [(title, title + 9), (address, address + 24)],
        "{:?}",
        line.links
    );
}
