//! 这个会话改过的文件（蓝图 `tui.md`「文件修改」，发版前 check 9，2026-11-13 主人 1113 初验）：照正文里编辑、写入成了的那几步
//! 按文件归在一起（同网页右侧栏的「文件修改」卡：只算编辑、写入，命令行改的不算；先改的在前），一个文件记下改它的每一步
//! （调用编号、调用的参数）和加减的行数。侧边栏那一块、点开以后的那一页都照这一份。
//!
//! 侧边栏每帧都排一遍（2026-11-28 审计第一批第 5 条）：加减几行照每一步记下的数（[`Step::changed_lines`]，工具结果到的那一刻
//! 比一次），不再每帧照参数重比；差异只在点开的那一页、对选中的那一个文件比（`ui/files_page.rs`）。
//!
//! [`Step::changed_lines`]: crate::transcript::Step::changed_lines

use std::path::PathBuf;

use serde_json::Value;

use crate::config::{Timeline, ToolKind};
use crate::core::ToolStatus;
use crate::transcript::{Step, StepKind, ToolState, Transcript};

/// 改一个文件的一步。
#[derive(Debug, Clone)]
pub struct Change<'a> {
    /// 调用编号：点开时照它问核心完整的差异（`view.detail`）；还没拿到的是 `None`。
    pub call: Option<String>,
    /// 调用的参数：核心的完整差异回来以前，照它比的差异先画（编辑的片段不带行号，`diff::from_args`）。
    pub args: &'a Value,
}

/// 改过的一个文件。
#[derive(Debug, Clone)]
pub struct Changed<'a> {
    /// 参数里写的路径（`file_path`）。
    pub path: String,
    /// 改它的几步，照先后。
    pub changes: Vec<Change<'a>>,
    /// 一共加了几行。
    pub added: usize,
    /// 一共删了几行。
    pub removed: usize,
}

/// 移进回收站的那件工具。
const TRASH: &str = "trash";

/// 成了的工具步（那一步、工具名、参数），照先后：撤销掉的那几轮（藏起来的条目）不算；没成的（出错、被拒、打断）、还没结果的
/// 不算。
fn done(t: &Transcript) -> impl DoubleEndedIterator<Item = (&Step, &str, &Value)> {
    t.entries
        .iter()
        .filter(|e| !e.hidden)
        .filter_map(|e| e.segment.as_ref())
        .flat_map(|s| s.steps.iter())
        .filter_map(|step| match &step.kind {
            StepKind::Tool {
                name,
                parsed,
                state: ToolState::Done(ToolStatus::Ok | ToolStatus::Other),
                ..
            } => Some((step, name.as_str(), parsed)),
            _ => None,
        })
}

/// `path` 这个文件最后一次是不是移进了回收站（它自己，或者装着它的目录）、后来没再写回来。`real` 把参数里写的路径换成绝对路径：
/// 前后两步的写法不一定一样。命令行删的认不出（同 [`of`]，命令行改的不算）。
pub fn trashed(
    t: &Transcript,
    timeline: &Timeline,
    path: &str,
    real: impl Fn(&str) -> PathBuf,
) -> bool {
    if !done(t).any(|(_, name, _)| name == TRASH) {
        return false;
    }
    let file = real(path);
    let last = done(t).rev().find_map(|(_, name, args)| {
        let at = |key: &str| args[key].as_str().filter(|p| !p.is_empty()).map(&real);
        if name == TRASH {
            // 写成 `path`、`filePath` 的核心也认。
            let gone = ["file_path", "path", "filePath"].into_iter().find_map(at)?;
            return file.starts_with(gone).then_some(true);
        }
        let wrote = timeline.kinds.get(name) == Some(&ToolKind::Edit);
        (wrote && at("file_path")? == file).then_some(false)
    });
    last == Some(true)
}

/// 这个会话改过的文件：成了的编辑、写入，撤销掉的那几轮不算。
pub fn of<'a>(t: &'a Transcript, timeline: &Timeline) -> Vec<Changed<'a>> {
    let mut out: Vec<Changed> = Vec::new();
    for (step, name, parsed) in done(t) {
        if timeline.kinds.get(name) != Some(&ToolKind::Edit) {
            continue;
        }
        let Some(path) = parsed["file_path"].as_str().filter(|p| !p.is_empty()) else {
            continue;
        };
        let Some((added, removed)) = step.changed_lines() else {
            continue;
        };
        let change = Change {
            call: step.call_id.clone(),
            args: parsed,
        };
        match out.iter_mut().find(|c| c.path == path) {
            Some(file) => {
                file.added += added;
                file.removed += removed;
                file.changes.push(change);
            }
            None => out.push(Changed {
                path: path.to_string(),
                added,
                removed,
                changes: vec![change],
            }),
        }
    }
    out
}

#[cfg(test)]
mod tests;
