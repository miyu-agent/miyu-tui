//! 测试用（2026-11-28 审计第一批第 7 条）：这个线程上当场问了几次文件系统，后台在问的等它们问回来。测试断言次数，不断言
//! 毫秒；照线程分开，测试并行跑互不干扰。

use std::cell::Cell;
use std::time::{Duration, Instant};

thread_local! {
    static FS_CALLS: Cell<usize> = const { Cell::new(0) };
}

/// 记一次当场问文件系统。
pub(super) fn count_fs() {
    FS_CALLS.with(|n| n.set(n.get() + 1));
}

/// 这个线程上到现在当场问了几次文件系统。
pub fn fs_calls() -> usize {
    FS_CALLS.with(Cell::get)
}

/// 等后台在问的都问回来、收下（最多等十秒，到了照样交回）。
pub fn settle() {
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        let flying = super::BOOK.with_borrow_mut(|book| {
            book.as_mut().map_or(0, |book| {
                book.collect();
                book.flying
            })
        });
        if flying == 0 || Instant::now() > until {
            return;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// 这个线程上同时在后台问的最多几个调成 `n`（先 `run_in_background`）：问的比上限多时，答案会在排一条的半路回来。
pub fn cap_flying(n: usize) {
    super::BOOK.with_borrow_mut(|book| {
        if let Some(book) = book.as_mut() {
            book.most_flying = n;
        }
    });
}
