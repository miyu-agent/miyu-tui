//! 运行状态行的词（蓝图 `tui.md`「运行状态行和排队的消息」第 1 条，2026-12-12 主人定词库归核心）：连上时（配置流重订以后
//! 也是）要一次 `status.words`，核心在配置流上推 `status.words.changed` 时整份换。两样的形状一样（[`Words`]）。

use serde_json::{Value, json};

use super::Command;
use crate::pulse::Words;

/// 要词库的方法：不带参数，核心照这个连接的语言给。
const METHOD: &str = "status.words";
/// 词库换了的推送（`config` 流上）。
const CHANGED: &str = "status.words.changed";

/// 要词库的请求：回应照 `tag` 交回（[`super::Update::Answer`]），用 [`Words::read`] 读；旧核心不认的回错误，词那一格空着。
pub fn ask(tag: u64) -> Command {
    Command::Ask {
        tag,
        method: METHOD,
        params: json!({}),
    }
}

/// 推来的词库换了：交回读出来的新的一份（形状不对的是错误，调的地方不换）；不是这条推送的是 `None`。
pub(super) fn pushed(message: &Value) -> Option<serde_json::Result<Words>> {
    (message["method"] == CHANGED).then(|| Words::read(&message["params"]))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{ask, pushed};
    use crate::core::Command;

    #[test]
    fn the_words_are_asked_for_by_name_and_taken_from_the_push() {
        let Command::Ask {
            tag,
            method,
            params,
        } = ask(7)
        else {
            panic!("是一条 Ask");
        };
        assert_eq!((tag, method, params), (7, "status.words", json!({})));
        let push = json!({"method": "status.words.changed", "params": {
            "language": "en", "dwell_ms": [1, 2], "quiet_ms": 3, "idle_ms": [4, 5],
            "tiers": [{"after": 0, "words": ["Pondering"]}]
        }});
        let words = pushed(&push).expect("是这条推送").expect("读得出");
        assert_eq!(words.tiers[0].words, ["Pondering"]);
        assert!(pushed(&json!({"method": "config.changed", "params": {}})).is_none());
        let broken = json!({"method": "status.words.changed", "params": {"tiers": 1}});
        assert!(matches!(pushed(&broken), Some(Err(_))), "写坏的不换");
    }
}
