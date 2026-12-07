//! 子代理状态行照树列（蓝图 `tui.md`「切进子会话」第 6 条，2026-12-06 主人：「切到有（+N）的那个会话才会显示树啊」）：停在主会话
//! 只列它派的那一层，自己又派了的写「（+N）」；切进哪个会话，从主会话到它这一路展开，路上每个会话派的挂在它底下，不在这一路
//! 上的照旧收着写「（+N）」（同一天主人定「只展开正在看的这一路」）。原来只列主会话那一层：切进有子代理的子代理看不到它派的，
//! 切进孙辈连自己在哪都看不到。

use super::{Board, Job};

/// 子代理状态行的一行。
#[derive(Debug, Clone)]
pub struct Row<'a> {
    /// 这个子代理。
    pub job: &'a Job,
    /// 派它的会话（停它时照这个会话停）。
    pub owner: String,
    /// 第几层：主会话派的是 0。
    pub depth: usize,
    /// 它在正在看的这一路上、它派的挂在底下了（不再写「（+N）」）。
    pub open: bool,
    /// 它是派它的会话第几个派出去的子代理（没起名字的写「子代理 N」，`jobs/name.rs`）。
    pub nth: usize,
}

impl<'a> Row<'a> {
    /// 这一行的子代理叫什么（`jobs/name.rs`）。
    pub fn name(&self) -> super::AgentName<'a> {
        let job = self.job;
        super::agent_name(&job.title, &job.job, job.session.as_deref(), self.nth)
    }
}

/// 照树列：`main` 是主会话，`path` 是从主会话派的那一个往下到正在看的会话的一路（看着主会话是空的），`board` 交回一个会话的
/// 任务表。每一层列在跑的，加上这一路上的那一个（报完了也留着，「切进子会话」第 5 条），照开始的先后。
pub fn rows<'a>(
    main: &str,
    path: &[String],
    board: &dyn Fn(&str) -> Option<&'a Board>,
) -> Vec<Row<'a>> {
    let mut out = Vec::new();
    let mut level = Some((main, 0));
    // 一层一层往下：这一层列完，接着列这一路上那一个派的（插在它底下）。
    let mut insert_at = 0;
    while let Some((owner, depth)) = level.take() {
        let Some(list) = board(owner) else {
            break;
        };
        let next = path.get(depth).map(String::as_str);
        let mut below = None;
        let mut added = Vec::new();
        for job in list.listed(next) {
            let open = next.is_some() && job.session.as_deref() == next;
            if open {
                below = Some(insert_at + added.len() + 1);
            }
            added.push(Row {
                job,
                owner: owner.to_string(),
                depth,
                open,
                nth: list.agent_nth(&job.job),
            });
        }
        let at = insert_at;
        out.splice(at..at, added);
        if let (Some(next), Some(pos)) = (next, below) {
            level = Some((next, depth + 1));
            insert_at = pos;
        }
    }
    out
}

/// 从主会话往下到 `viewing` 的一路（不含主会话）：`parent` 交回一个会话是哪个会话派的。找不到的（还没订阅上、不是这棵树里的）
/// 只有它自己。
pub fn path_to(main: &str, viewing: &str, parent: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
    let mut path = vec![viewing.to_string()];
    let mut at = viewing.to_string();
    while let Some(up) = parent(&at) {
        if up == main || path.contains(&up) {
            break;
        }
        path.push(up.clone());
        at = up;
    }
    path.reverse();
    path
}

#[cfg(test)]
mod tests;
