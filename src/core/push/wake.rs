//! 到点交进来的那一句：循环、AI 自己挂的定时触发（核心 J-2、LO-1、FX-21）。

use serde_json::Value;

use super::Push;

/// 到点交进来、不是人写的那一句（`by` 是 `schedule`）：循环（`by.loop` 是 `fixed`、`dynamic`，核心 J-2、LO-1）、AI 自己挂的
/// 定时触发（没有 `loop`、没有 `person`，核心 FX-21）读成 [`Push::Wake`]，序号是 `seq`；出厂的那句（`by.builtin`）不带字。
/// 人建的定时任务（`by.person`）交的是人写的那句，人敲 `/loop` 当场开的第一轮带着人敲的那一行（`body.command`，核心 FX-15），
/// 都是 `None`（照你说的画）。
pub fn wake(event: &Value, seq: u64) -> Option<Push> {
    let by = &event["by"];
    if by["kind"] != "schedule" || super::typed_text(&event["body"]).is_some() {
        return None;
    }
    let looping = by["loop"].is_string();
    if !looping && by["person"] == true {
        return None;
    }
    let text = (by["builtin"] != true).then(|| words(&event["body"]));
    Some(Push::Wake { seq, text, looping })
}

/// 这一句的字（几段字照先后用换行接起来，去掉前后空白）。
fn words(body: &Value) -> String {
    super::blocks(body)
        .filter_map(|b| b["text"].as_str())
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}
