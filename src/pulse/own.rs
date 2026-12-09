//! 人自己加的词（蓝图 `tui.md`「运行状态行和排队的消息」第 1b 条，2026-12-10 主人定）：终端软件包清单的
//! `[settings.status_words]`（一串字，每个最多 40 字）、`[settings.status_words_only]`（开关，出厂关）。
//! 加的词接在出厂词后面一起轮换，不分语言、不分档；开着「只用自己的」时只挑自己的，一个都没写的照旧用出厂的。
//! 跟着配置流换，改了当场照新的挑；换语言、换主题时出厂词库重读，这一份不动。

use serde_json::Value;

/// 自己加的词和「只用自己的」。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Own {
    /// 自己加的词，照写的先后，空的、全是空白的不算。
    pub words: Vec<String>,
    /// 只用自己的。
    pub only: bool,
}

impl Own {
    /// 两项在终端软件包里的名字。
    pub const KEYS: [&'static str; 2] = ["tui.status_words", "tui.status_words_only"];

    /// 照 `config.get` 读来的两项改：读到了的盖上；没有这一项的（旧核心、旧清单）照原样。
    pub fn apply(&mut self, got: &Value) {
        let [words, only] = Self::KEYS.map(|key| &got["items"][key]);
        if let Some(list) = words.get("value").and_then(Value::as_array) {
            self.words = list
                .iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|w| !w.is_empty())
                .map(str::to_string)
                .collect();
        } else if words.is_object() && words.get("value").is_none_or(Value::is_null) {
            // 写过又删掉了的：核心交回没有值，回到一个都没加。
            self.words.clear();
        }
        if let Some(only) = only.get("value").and_then(Value::as_bool) {
            self.only = only;
        }
    }

    /// 这一档挑词的范围：出厂这一档的 `shipped` 接上自己的；开着「只用自己的」又写了词的，只有自己的。
    pub fn pool<'a>(&'a self, shipped: &'a [String]) -> Vec<&'a String> {
        if self.only && !self.words.is_empty() {
            return self.words.iter().collect();
        }
        shipped.iter().chain(&self.words).collect()
    }
}
