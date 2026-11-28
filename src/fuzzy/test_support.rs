//! 测试用的计数（2026-11-28 审计第一批第 6 条、第三批 MT-35）：照先后找时往后看了几个字、切截时试了几截。测试断言次数，
//! 不断言毫秒，机器忙闲不影响；照线程分开，测试并行跑互不干扰。

use std::cell::Cell;

thread_local! {
    static STEPS: Cell<usize> = const { Cell::new(0) };
    static PIECES: Cell<usize> = const { Cell::new(0) };
}

/// 照先后找时往后看了 `n` 个字。
pub(super) fn count_steps(n: usize) {
    STEPS.with(|c| c.set(c.get() + n));
}

/// 切截时试了一截（每截要在每个字段里整段找一遍）。
pub(super) fn count_piece() {
    PIECES.with(|c| c.set(c.get() + 1));
}

/// 清零，交回清零以前的：（往后看的字数，试的截数）。
pub(super) fn take_counts() -> (usize, usize) {
    (STEPS.with(|c| c.replace(0)), PIECES.with(|c| c.replace(0)))
}
