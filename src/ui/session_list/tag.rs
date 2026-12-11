//! 标题后面那一格（蓝图「会话列表」第 1 条和它的子条）：终端集成开的写「终端集成」（2026-10-21），列进来的场所会话（核心
//! VL-1）写它的组名：`package.list` 里声明列出它的那个包的 `connection.sessions`，还没有的写包编号。别的会话没有这一格。

use std::collections::HashMap;

use crate::core::SessionInfo;

/// 这个会话标题后面写什么；没有的是 `None`。`terminal` 是「终端集成」那几个字，`groups` 是包编号 → 组名。
pub fn of<'a>(
    info: &'a SessionInfo,
    terminal: &'a str,
    groups: &'a HashMap<String, String>,
) -> Option<&'a str> {
    if info.terminal {
        return Some(terminal);
    }
    let package = info.listed_by.as_deref()?;
    Some(groups.get(package).map_or(package, String::as_str))
}
