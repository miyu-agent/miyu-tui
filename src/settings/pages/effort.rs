//! 软件包的思考强度项（`type: "effort"`，核心 PC-5；蓝图「配置页」第 43a 条的子条目）：清单写的控件是 `text`，这里画成
//! 下拉。第一行跟随模型自己的设置（选了去掉这一项），后面是它跟着的那一项（`model`，完整键）现在选的模型的档位，照同一份
//! `model.list` 的 `facts.reasoning`，挑法同对话里的 `/effort`（`core/efforts.rs`：池不给档位）。那一项没值的照它的默认，
//! 也没有的只剩第一行。每次 `Enter` 现算，同一页里刚改的模型（草稿里的、刚存成的）当场照新的列。存着的值不在档位里的照原样
//! 多列一行，能留着；存的是档位原样的字，核心不拿它和档位对。

use serde_json::Value;

use super::Texts;
use super::choose::{Choice, Choose};
use super::schema::Item;
use crate::settings::Settings;
use crate::settings::popup::Popup;

/// 思考强度项的类型。
pub const KIND: &str = "effort";

/// 选择窗的一行行：第一行（值是 `null`，跟随模型或这一项自己的默认）叫 `first`，后面是档位，`stored` 不在里面的补在最后。
fn choices(levels: &[String], stored: &Value, first: &str) -> Vec<Choice> {
    let row = |value: Value, label: String| Choice {
        value,
        label,
        note: None,
        off: None,
        description: None,
        notice: None,
    };
    let mut list = vec![row(Value::Null, first.to_string())];
    list.extend(levels.iter().map(|l| {
        row(
            Value::String(l.clone()),
            crate::tabs::printable(l).into_owned(),
        )
    }));
    if let Some(text) = stored.as_str()
        && !list.iter().any(|c| &c.value == stored)
    {
        list.push(row(
            stored.clone(),
            crate::tabs::printable(text).into_owned(),
        ));
    }
    list
}

impl Settings {
    /// `Enter` 思考强度项：照跟着的那一项现在选的模型开下拉，停在存着的值上。
    pub(super) fn open_effort(&mut self, item: &Item, value: &Value, texts: &Texts) {
        let levels = item
            .effort_model
            .as_deref()
            .and_then(|key| self.picked_model(key))
            .and_then(|reference| {
                let data = self.data.as_ref()?;
                Some(data.efforts.levels_of(&reference).to_vec())
            })
            .unwrap_or_default();
        // 存着空的字同没设：停在第一行。
        let value = match value {
            Value::String(text) if text.is_empty() => &Value::Null,
            value => value,
        };
        // 这一项自己写了默认的（核心 PC-5 允许）：去掉以后用的是这个默认，不是跟随模型，第一行照它写
        let first = match item.default.as_str().filter(|d| !d.is_empty()) {
            Some(own) => texts
                .effort_default
                .replace("{value}", &crate::tabs::printable(own)),
            None => texts.effort_follow.clone(),
        };
        let list = choices(&levels, value, &first);
        let choose = Choose::open(&item.key, &item.name, list, value);
        self.popup = Some(Popup::Choose(choose));
    }

    /// 选模型的那一项（完整键）现在的引用：草稿里改了的照草稿（还在存着的也在草稿里），没改的照系统配置写着的（刚存成、
    /// 还没重读回来的也已经在里面；包的设置只写系统配置这一层）；都没有的照清单的默认。
    fn picked_model(&self, key: &str) -> Option<String> {
        let data = self.data.as_ref()?;
        let written = self.draft.value(key, data).filter(|v| !v.is_null());
        let default = || {
            let schema = self.more.schema.as_ref()?;
            schema
                .items
                .iter()
                .find(|i| i.key == key)
                .map(|i| &i.default)
        };
        written
            .or_else(default)
            .and_then(Value::as_str)
            .filter(|r| !r.is_empty())
            .map(str::to_string)
    }
}

#[cfg(test)]
mod tests;
