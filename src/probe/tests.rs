//! 在后台问文件系统（`probe.rs`，2026-11-28 审计第一批第 7 条）：装了叫醒的线程头一回不知道、问回来叫醒；没装的当场问；
//! 同时在问的有上限，同一个问题不排第二遍。

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::{exists, fs_calls, lines, revision, run_in_background, settle};

/// 在临时目录里写一个两行的文件，交回路径。
fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("miyu-tui-probe-unit-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(name);
    std::fs::write(&file, "一\n二").unwrap();
    file
}

/// 这个线程以后在后台问；交回叫醒了几次。
fn background() -> Arc<AtomicUsize> {
    let woke = Arc::new(AtomicUsize::new(0));
    let count = woke.clone();
    run_in_background(Arc::new(move || {
        count.fetch_add(1, Ordering::SeqCst);
    }));
    woke
}

#[test]
fn without_a_wake_the_answer_is_looked_up_on_the_spot() {
    let file = scratch("当场.txt");
    let before = fs_calls();
    assert_eq!(exists(&file), Some(true));
    assert_eq!(lines(&file), Some(Some(2)), "最后一行没有换行也算一行");
    assert_eq!(exists(&file.with_extension("没有")), Some(false));
    assert_eq!(fs_calls() - before, 3);
}

#[test]
fn with_a_wake_the_first_answer_comes_back_later_and_wakes_once() {
    let woke = background();
    let file = scratch("后台.txt");
    let before = (fs_calls(), revision());
    assert_eq!(exists(&file), None, "头一回还不知道");
    assert_eq!(exists(&file), None, "问着的不再排一遍");
    settle();
    assert_eq!(exists(&file), Some(true));
    assert_eq!(woke.load(Ordering::SeqCst), 1, "问回来叫醒一次");
    assert_eq!(revision(), before.1 + 1, "答案变了一次");
    assert_eq!(fs_calls(), before.0, "这个线程上一次都没问文件系统");
}

/// 在后台问着的有几个（只有命名管道那一条用，Windows 上不编）。
#[cfg(unix)]
fn flying() -> usize {
    super::BOOK.with_borrow(|book| book.as_ref().map_or(0, |b| b.flying))
}

#[cfg(unix)]
#[test]
fn a_hung_path_does_not_hang_the_drawing_thread() {
    // 没有写的一端的命名管道：读它的那一下一直等着，同挂死的网络盘上的文件。问它的这个线程照常往下走；同时在问的只有
    // 几个，满了别的先照不知道画。
    background();
    let dir = std::env::temp_dir().join(format!("miyu-tui-probe-hung-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let pipes: Vec<_> = (0..2 * super::MOST_FLYING)
        .map(|n| {
            let pipe = dir.join(format!("{n}.fifo"));
            let made = std::process::Command::new("mkfifo").arg(&pipe).status();
            assert!(made.unwrap().success());
            pipe
        })
        .collect();
    for pipe in &pipes {
        assert_eq!(lines(pipe), None, "还不知道，不等它");
        assert!(flying() <= super::MOST_FLYING);
    }
    assert_eq!(flying(), super::MOST_FLYING, "挂着的占满了");
    let file = scratch("排不上.txt");
    assert_eq!(exists(&file), None, "满了，先不问");
    assert_eq!(flying(), super::MOST_FLYING);
    // 挂着的那几个等到了（写的一端开了又关）：问回来，别的接着能问。
    for pipe in &pipes[..super::MOST_FLYING] {
        drop(std::fs::OpenOptions::new().write(true).open(pipe).unwrap());
    }
    settle();
    assert_eq!(lines(&pipes[0]), Some(Some(0)));
    assert_eq!(exists(&file), None, "这一回排上了");
    settle();
    assert_eq!(exists(&file), Some(true));
    drop(std::fs::remove_dir_all(&dir));
}

#[test]
fn after_a_tool_result_the_kept_answers_are_asked_again() {
    // 记着的答案没过期也重问：工具（或者人自己跑的命令）可能改了文件，问回来变了才叫醒。
    let woke = background();
    let file = scratch("改了.txt");
    assert_eq!(lines(&file), None);
    settle();
    assert_eq!(lines(&file), Some(Some(2)));
    std::fs::write(&file, "一\n二\n三\n").unwrap();
    assert_eq!(lines(&file), Some(Some(2)), "还没过期，照记着的");
    super::refresh();
    assert_eq!(lines(&file), Some(Some(2)), "先照记着的画");
    settle();
    assert_eq!(lines(&file), Some(Some(3)));
    assert_eq!(woke.load(Ordering::SeqCst), 2, "问回来变了才叫醒");
}
