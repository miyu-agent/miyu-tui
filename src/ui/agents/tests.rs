//! 子代理状态行的画法（`agents.rs`）。

use std::time::{Duration, Instant};

use ratatui::style::Style;
use unicode_width::UnicodeWidthStr;

use super::Tree;
use super::{height, lines};
use crate::config::Config;
use crate::core::{JobEnd, JobReason, JobStart};
use crate::jobs::tree::Row;
use crate::jobs::{Board, Job};

fn agent(
    board: &mut Board,
    job: &str,
    title: &str,
    session: &str,
    t0: Instant,
    doing: &str,
    tokens: u64,
) {
    let start = JobStart {
        call_id: String::new(),
        job: job.into(),
        agent: true,
        title: title.into(),
        session: Some(session.into()),
        foreground: false,
        fork: false,
    };
    board.start(&start, None, t0);
    let row = board.agent_mut(session).unwrap();
    row.doing = doing.into();
    row.tokens = tokens;
}

/// 一份任务表列的，当主会话派的那一层（不展开）。
fn flat(jobs: Vec<&Job>) -> Vec<Row<'_>> {
    jobs.into_iter()
        .enumerate()
        .map(|(i, job)| Row {
            job,
            owner: "m".into(),
            depth: 0,
            open: false,
            nth: i + 1,
        })
        .collect()
}

/// 树里的一行。
fn row<'a>(job: &'a Job, owner: &str, depth: usize, open: bool) -> Row<'a> {
    Row {
        job,
        owner: owner.into(),
        depth,
        open,
        nth: 1,
    }
}

fn texts(rows: &[ratatui::text::Line]) -> Vec<String> {
    rows.iter().map(|l| l.to_string()).collect()
}

#[test]
fn a_blank_then_the_main_session_then_one_row_per_agent() {
    let config = Config::builtin().unwrap();
    let mut board = Board::default();
    assert_eq!(
        height(board.listed(None).len(), 5),
        0,
        "没有子代理：不占地方"
    );
    let t0 = Instant::now();
    agent(
        &mut board,
        "j1",
        "查旧版缓存",
        "s1",
        t0,
        "读 docs/fixed",
        12_400,
    );
    agent(&mut board, "j2", "找主题映射", "s2", t0, "列 themes", 800);
    let none = |_: &str| 0;
    let main = Tree {
        viewing: None,
        nested: &none,
        hover: None,
        focus: None,
        top: 0,
    };
    let listed = flat(board.listed(None));
    let later = t0 + Duration::from_secs(65);
    let text = texts(&lines(&listed, &config, 70, 5, &main, later));
    assert_eq!(text[0], "");
    assert_eq!(text[1], "  ● 主会话", "前面留两格给箭头");
    assert!(
        text[2].starts_with("  ○ 查旧版缓存  读 docs/fixed"),
        "{}",
        text[2]
    );
    assert!(
        text[2].ends_with("12.4k · 1m 05s"),
        "token 在用时左边：{}",
        text[2]
    );
    // 名字、正在做什么各对齐成一列，用时靠右。
    let doing = |t: &str, what: &str| t[..t.find(what).unwrap()].width();
    assert_eq!(doing(&text[2], "读"), doing(&text[3], "列"));
    assert_eq!(text[2].width(), 70);
    assert_eq!(text[3].width(), 70);
    assert!(text[3].ends_with("800 · 1m 05s"), "{}", text[3]);
    assert_eq!(height(listed.len(), 5), 4);
    // 超过上限的收成一行。
    assert_eq!(height(listed.len(), 1), 4);
    let short = lines(&listed, &config, 70, 1, &main, t0);
    assert_eq!(short.last().unwrap().to_string(), "  还有 1 个");
}

#[test]
fn a_forked_agent_has_the_fork_mark_before_its_name() {
    // 2026-10-26 项目主人：fork 出来的子代理名字前面加分叉图标，别的照旧。
    let config = Config::builtin().unwrap();
    let mut board = Board::default();
    let t0 = Instant::now();
    agent(&mut board, "j1", "查旧版缓存", "s1", t0, "", 0);
    agent(&mut board, "j2", "分头查", "s2", t0, "", 0);
    board.agent_mut("s2").unwrap().fork = true;
    let none = |_: &str| 0;
    let main = Tree {
        viewing: None,
        nested: &none,
        hover: None,
        focus: None,
        top: 0,
    };
    let text = texts(&lines(&flat(board.listed(None)), &config, 70, 5, &main, t0));
    let fork = &config.icons.fork;
    assert!(
        text[3].starts_with(&format!("  ○ {fork}分头查")),
        "{text:?}"
    );
    assert!(text[2].starts_with("  ○ 查旧版缓存"), "别的照旧：{text:?}");
}

#[test]
fn the_focused_row_has_a_magenta_arrow_and_plain_text_and_the_rest_are_dim() {
    // 2026-09-30 项目主人：左边箭头品红，选中那一行照常的颜色，别的暗；主会话那一行也能选中（原来选不中，切不回去）。
    let config = Config::builtin().unwrap();
    let mut board = Board::default();
    let t0 = Instant::now();
    agent(&mut board, "j1", "查旧版缓存", "s1", t0, "", 0);
    agent(&mut board, "j2", "找主题映射", "s2", t0, "", 0);
    let none = |_: &str| 0;
    let at = |focus| Tree {
        viewing: None,
        nested: &none,
        hover: None,
        focus,
        top: 0,
    };
    let listed = flat(board.listed(None));
    let second = lines(&listed, &config, 70, 5, &at(Some(2)), t0);
    assert!(
        second[3].to_string().starts_with("❯ ○ 找主题映射"),
        "焦点那一行左边一个箭头"
    );
    assert_eq!(second[3].spans[0].style, crate::theme::picked(), "箭头品红");
    assert_eq!(second[3].spans[1].style, Style::new(), "字照常的颜色");
    assert!(second[2].to_string().starts_with("  ○ 查旧版缓存"));
    assert_eq!(second[2].spans[1].style, crate::theme::dim());
    assert_eq!(
        second[1].spans[1].style,
        crate::theme::dim(),
        "焦点在别处：正在看的主会话也暗"
    );
    let main = lines(&listed, &config, 70, 5, &at(Some(0)), t0);
    assert_eq!(main[1].to_string(), "❯ ● 主会话");
    assert_eq!(main[1].spans[0].style, crate::theme::picked());
    assert_eq!(main[1].spans[1].style, Style::new());
    assert_eq!(main[2].spans[1].style, crate::theme::dim());
    // 焦点不在这一块：正在看的那一行照常，别的暗。
    let idle = lines(&listed, &config, 70, 5, &at(None), t0);
    assert_eq!(idle[1].spans[1].style, Style::new());
    assert_eq!(idle[2].spans[1].style, crate::theme::dim());
}

#[test]
fn the_session_being_viewed_is_the_solid_dot_and_nested_ones_are_counted() {
    // 2026-09-30 项目主人要切进子会话：正在看的那个实心圆，主会话变空心；它自己又派了的写（+N）。
    let config = Config::builtin().unwrap();
    let mut board = Board::default();
    let t0 = Instant::now();
    agent(&mut board, "j1", "查旧版缓存", "s1", t0, "", 0);
    agent(&mut board, "j2", "找主题映射", "s2", t0, "", 0);
    let nested = |s: &str| usize::from(s == "s1") * 2;
    let tree = Tree {
        viewing: Some("s2"),
        nested: &nested,
        hover: None,
        focus: None,
        top: 0,
    };
    let text = texts(&lines(
        &flat(board.listed(Some("s2"))),
        &config,
        70,
        5,
        &tree,
        t0,
    ));
    assert_eq!(text[1], "  ○ 主会话");
    assert!(text[2].starts_with("  ○ 查旧版缓存（+2）"), "{}", text[2]);
    assert!(text[3].starts_with("  ● 找主题映射"), "{}", text[3]);
}

#[test]
fn the_branch_being_viewed_hangs_under_its_sender_and_lines_up() {
    // 2026-12-06 主人：「是切到有（+N）的那个会话才会显示树啊」。切进订餐（团建队长派的）：从主会话到它这一路展开，连线落在
    // 上一层那个圆的那一列；展开了的不写（+N），路外的照旧写；正在做什么那一列对齐。
    let config = Config::builtin().unwrap();
    let t0 = Instant::now();
    let (mut main, mut lead, mut order) = (Board::default(), Board::default(), Board::default());
    agent(&mut main, "j1", "团建队长", "a", t0, "派活", 0);
    agent(&mut main, "j2", "另一个", "b", t0, "写报告", 0);
    agent(&mut lead, "j1", "订餐", "a1", t0, "执行命令", 0);
    agent(&mut order, "j1", "查菜单", "a1x", t0, "读文件", 0);
    let rows = vec![
        row(main.listed(None)[0], "m", 0, true),
        row(lead.listed(None)[0], "a", 1, true),
        row(order.listed(None)[0], "a1", 2, false),
        row(main.listed(None)[1], "m", 0, false),
    ];
    let nested = |s: &str| usize::from(s == "a" || s == "b") * 2;
    let tree = Tree {
        viewing: Some("a1"),
        nested: &nested,
        hover: None,
        focus: None,
        top: 0,
    };
    let text = texts(&lines(&rows, &config, 70, 9, &tree, t0));
    assert!(
        text[2].starts_with("  ○ 团建队长  "),
        "展开了的不写（+N）：{}",
        text[2]
    );
    assert!(text[3].starts_with("  └ ● 订餐"), "{}", text[3]);
    assert!(text[4].starts_with("    └ ○ 查菜单"), "{}", text[4]);
    assert!(
        text[5].starts_with("  ○ 另一个（+2）"),
        "路外的照旧收着：{}",
        text[5]
    );
    let column = |line: &str, word: &str| line[..line.find(word).unwrap()].width();
    assert_eq!(
        column(&text[3], "执行命令"),
        column(&text[5], "写报告"),
        "{text:?}"
    );
    assert_eq!(
        column(&text[4], "读文件"),
        column(&text[5], "写报告"),
        "{text:?}"
    );
}

#[test]
fn the_viewed_agent_stays_listed_after_it_reports() {
    // 2026-09-30 项目主人：子代理报完了底下那一块没了，切不回主会话。正在看它的留着，写它怎么结束的。
    let config = Config::builtin().unwrap();
    let mut board = Board::default();
    let t0 = Instant::now();
    agent(
        &mut board,
        "j1",
        "慢慢读",
        "s1",
        t0,
        "执行命令 · sleep 20",
        2300,
    );
    let end = JobEnd {
        job: "j1".into(),
        reason: JobReason::Finished,
        exit_code: None,
        signal: None,
        duration_ms: Some(22_000),
        text: "读完了".into(),
    };
    board.end(&end, t0 + Duration::from_secs(22));
    assert!(board.listed(None).is_empty(), "回到主会话：报完了的不列");
    let listed = flat(board.listed(Some("s1")));
    assert_eq!(height(listed.len(), 5), 3);
    let none = |_: &str| 0;
    let tree = Tree {
        viewing: Some("s1"),
        nested: &none,
        hover: None,
        focus: None,
        top: 0,
    };
    let text = texts(&lines(
        &listed,
        &config,
        70,
        5,
        &tree,
        t0 + Duration::from_secs(99),
    ));
    assert!(text[2].starts_with("  ● 慢慢读  完成"), "{}", text[2]);
    assert!(
        text[2].ends_with("2.3k · 22s"),
        "用时停在报完的时候：{}",
        text[2]
    );
}

#[test]
fn the_shown_rows_scroll_with_the_focus_and_the_folded_line_counts_both_ends() {
    // 2026-12-07 验收：20 个子代理时焦点停在第 5 个，后面的选不到。露着的那一截跟着焦点滚，收起来的那一行照上面、下面
    // 各藏了几个写；焦点照列着的第几个认，不照画在第几行认。
    let config = Config::builtin().unwrap();
    let mut board = Board::default();
    let t0 = Instant::now();
    for i in 1..=20 {
        agent(
            &mut board,
            &format!("j{i}"),
            &format!("代理{i:02}"),
            &format!("s{i}"),
            t0,
            "",
            0,
        );
    }
    let none = |_: &str| 0;
    let at = |focus, top| Tree {
        viewing: None,
        nested: &none,
        hover: None,
        focus,
        top,
    };
    let listed = flat(board.listed(None));
    let first = texts(&lines(&listed, &config, 70, 5, &at(None, 0), t0));
    assert_eq!(first.len(), 8, "高度照旧：空行、主会话、5 行、收起来的一行");
    assert_eq!(first[7], "  还有 15 个", "只有下面藏着的照原来写");
    let middle = texts(&lines(&listed, &config, 70, 5, &at(Some(7), 3), t0));
    assert_eq!(middle.len(), 8);
    assert!(middle[2].starts_with("  ○ 代理04"), "{middle:?}");
    assert!(middle[6].starts_with("  ○ 代理08"), "{middle:?}");
    assert!(
        middle[5].starts_with("❯ ○ 代理07"),
        "焦点停的第 7 行是列着的第 7 个（第 0 行是主会话），画在露着的第 4 行：{middle:?}"
    );
    assert_eq!(middle[7], "  ↑ 还有 3 个 · ↓ 还有 12 个");
    let last = texts(&lines(&listed, &config, 70, 5, &at(Some(20), 15), t0));
    assert!(last[6].starts_with("❯ ○ 代理20"), "{last:?}");
    assert_eq!(last[7], "  ↑ 还有 15 个");
    let over = texts(&lines(&listed, &config, 70, 5, &at(None, 99), t0));
    let end = texts(&lines(&listed, &config, 70, 5, &at(None, 15), t0));
    assert_eq!(over, end, "滚过头的照最后一截画");
}

#[test]
fn an_unnamed_agent_is_the_nth_agent_its_session_sent() {
    // 2026-12-07 真窗口复验：没起名字的那一行只剩一个「○」。照网页写「子代理 N」，N 只数子代理、不数后台命令。
    let config = Config::builtin().unwrap();
    let mut board = Board::default();
    let t0 = Instant::now();
    let shell = JobStart {
        call_id: String::new(),
        job: "j1".into(),
        agent: false,
        title: "cargo test".into(),
        session: None,
        foreground: false,
        fork: false,
    };
    board.start(&shell, None, t0);
    agent(&mut board, "j2", "", "s2", t0, "", 0);
    agent(&mut board, "j3", "j3", "s3", t0, "", 0);
    agent(&mut board, "j4", "查资料", "s4", t0, "", 0);
    let none = |_: &str| 0;
    let main = Tree {
        viewing: None,
        nested: &none,
        hover: None,
        focus: None,
        top: 0,
    };
    let listed = crate::jobs::tree::rows("m", &[], &|_: &str| Some(&board));
    let text = texts(&lines(&listed, &config, 70, 5, &main, t0));
    assert!(text[2].starts_with("  ○ 子代理 1 "), "{}", text[2]);
    assert!(text[3].starts_with("  ○ 子代理 2 "), "{}", text[3]);
    assert!(text[4].starts_with("  ○ 查资料 "), "{}", text[4]);
}
