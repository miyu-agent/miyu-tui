//! 照 crossterm 在 Windows 上的读法演：一次只读一条记录，不当事件的那条答「没有」。

use std::cell::RefCell;
use std::collections::VecDeque;
use std::io;

use super::until_empty;

/// 一条输入记录：`None` 是单独的 Shift 这种不当事件的。
type Record = Option<char>;

/// 照读按键的线程那样拿一批：读到第一个以后问到没有为止。
fn batches(records: &[Record]) -> Vec<String> {
    let queue: RefCell<VecDeque<Record>> = RefCell::new(records.iter().copied().collect());
    let mut out = Vec::new();
    let next = RefCell::new(None);
    let ask = || {
        *next.borrow_mut() = queue.borrow_mut().pop_front().flatten();
        Ok(next.borrow().is_some())
    };
    let waiting = || !queue.borrow().is_empty();
    while waiting() {
        let mut batch = String::new();
        while until_empty(ask, waiting) {
            batch.extend(next.borrow_mut().take());
        }
        out.push(batch);
    }
    out
}

#[test]
fn a_shift_on_its_own_does_not_cut_the_paste() {
    // 粘贴「ok\nHi」：H 前后各有一条单独的 Shift，整段还是一批，回车后面跟着字。
    let records = [
        Some('o'),
        Some('k'),
        Some('\r'),
        None,
        Some('H'),
        None,
        Some('i'),
    ];
    assert_eq!(batches(&records), ["ok\rHi"]);
}

#[test]
fn nothing_queued_answers_at_once() {
    let mut asked = 0;
    let more = until_empty(
        || {
            asked += 1;
            Ok(false)
        },
        || false,
    );
    assert!(!more);
    assert_eq!(asked, 1, "没有就当场收，不再问");
}

#[test]
fn a_terminal_that_cannot_be_read_ends_the_batch() {
    // 读不了时控制台里还排着也不接着问，不空转。
    assert!(!until_empty(|| Err(io::Error::other("读不了")), || true));
}
