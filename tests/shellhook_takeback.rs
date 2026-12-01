//! shell 里发错了马上 Ctrl+C（2026-12-02 主人：「运行错命令，被发给了 shellhook 集成，然后我立马就中断了。这个时候我再去看
//! 会话列表就会出现那个消息新建的会话」）：AI 还没开始做事就被打断的撤掉这一轮，这句话新开了会话的连会话一起删；已经出了
//! 字的照旧留着（图纸 `shellhook.md`「say」第 7 条）。真 `shellhook say` 连一份照剧本回话的核心。
#![cfg(unix)]

mod support;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use miyu_session::testkit::{Play, Script};
use support::{Home, Tui};

/// 起 `shellhook say` 说 `text`（不带 shell 的编号：照账号那一个终端会话）。
fn say(home: &Home, text: &str) -> Tui {
    let input = home.root().join("said");
    std::fs::write(&input, text).expect("写得进去");
    let input = input.display().to_string();
    home.tui_args_with("zh_CN.UTF-8", &["shellhook", "say", "--input", &input], &[])
}

/// 数据根里的会话目录。
fn sessions(home: &Home) -> Vec<PathBuf> {
    std::fs::read_dir(home.data().sessions_dir())
        .map(|dir| {
            dir.filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| p.is_dir())
                .collect()
        })
        .unwrap_or_default()
}

/// 一个会话目录里所有日志（`*.jsonl`，一层层往下找）接起来。
fn log(dir: &Path) -> String {
    let mut text = String::new();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            text.push_str(&log(&path));
        } else if path.extension().is_some_and(|e| e == "jsonl") {
            text.push_str(&std::fs::read_to_string(&path).unwrap_or_default());
        }
    }
    text
}

/// 所有会话的日志里 `kind` 这种事件有几条。
fn count(home: &Home, kind: &str) -> usize {
    let needle = format!("\"kind\":\"{kind}\"");
    sessions(home)
        .iter()
        .map(|dir| log(dir).matches(&needle).count())
        .sum()
}

/// 等到 `check` 成立，最多 [`support::WAIT`]。
fn wait(tui: &mut Tui, what: &str, check: impl Fn(&mut Tui) -> bool) {
    let end = Instant::now() + support::WAIT;
    while !check(tui) {
        assert!(
            Instant::now() < end,
            "等不到{what}：\n{}",
            tui.lines().join("\n")
        );
        tui.pump(Duration::from_millis(50));
    }
}

/// 等这一轮开起来（日志里第 `n` 条 `turn.started`）再按 Ctrl+C，等程序退出。
fn interrupt_after_start(home: &Home, tui: &mut Tui, n: usize) {
    wait(tui, "开轮", |_| count(home, "turn.started") >= n);
    tui.pump(Duration::from_millis(300));
    tui.send(b"\x03");
    wait(tui, "退出", Tui::exited);
}

#[test]
fn an_interrupt_before_she_starts_in_a_new_session_deletes_it() {
    let home = Home::new(Script::new([Play::Stalls]));
    let mut tui = say(&home, "ls -la 打错了");
    interrupt_after_start(&home, &mut tui, 1);
    assert!(
        sessions(&home).is_empty(),
        "新开的会话删掉了：{:?}",
        sessions(&home)
    );
}

#[test]
fn an_interrupt_before_she_starts_in_an_old_session_only_reverts_the_turn() {
    let home = Home::new(Script::new([Play::Says("好的。"), Play::Stalls]));
    let mut first = say(&home, "记一下");
    wait(&mut first, "第一轮说完", Tui::exited);
    assert_eq!(count(&home, "turn.ended"), 1);
    let mut tui = say(&home, "git stauts");
    interrupt_after_start(&home, &mut tui, 2);
    assert_eq!(count(&home, "turn.reverted"), 1, "这一轮撤掉了");
    assert_eq!(sessions(&home).len(), 1, "接着的那个会话还在");
    assert!(
        log(&sessions(&home)[0]).contains("记一下"),
        "以前的那一轮还在"
    );
}

#[test]
fn an_interrupt_after_she_has_spoken_keeps_the_session_and_the_turn() {
    // `Holds` 先吐一个「…」再停住：她开口了，打断以后这一轮、这个会话都留着。
    let home = Home::new(Script::new([Play::Holds]));
    let mut tui = say(&home, "说两句");
    wait(&mut tui, "开口", |t| t.shows("…"));
    tui.send(b"\x03");
    wait(&mut tui, "退出", Tui::exited);
    wait(&mut tui, "这一轮结束", |_| {
        count(&home, "turn.ended") >= 1
    });
    tui.pump(Duration::from_millis(500));
    assert_eq!(sessions(&home).len(), 1, "会话留着");
    assert_eq!(count(&home, "turn.reverted"), 0, "这一轮留着");
}
