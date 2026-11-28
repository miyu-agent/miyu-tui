//! 测试用的计数（2026-11-28 审计第一批第 5 条）：这个线程上照参数真比了几次（差异缓存没命中）。测试断言次数，不断言毫秒，
//! 机器忙闲不影响；照线程分开，测试并行跑互不干扰。

use std::cell::Cell;

thread_local! {
    static COMPARED: Cell<usize> = const { Cell::new(0) };
}

/// 记一次（`cache.rs` 没命中、照参数比的时候）。
pub(super) fn count_compare() {
    COMPARED.with(|n| n.set(n.get() + 1));
}

/// 这个线程上到现在照参数比了几次。
pub fn compared() -> usize {
    COMPARED.with(Cell::get)
}
