//! 软件包的依赖（蓝图 `tui.md` 第 43c 条预览块的「依赖」「被依赖」；2026-12-04 主人选的，同网页 `market-model.js`）：依赖照索引的原样是编号，
//! 或者带版本下限的 `编号>=版本`（核心 PK-2）；照名字写、带下限的接「>=版本」；每一项后面接本机的情况（够的「已安装」，会一起装、一起升的
//! 照实写，这个软件已经装着却缺的「没有安装」「版本不够」）；被依赖照软件源的列表反查。纯的，不碰画面。

use super::Store;

/// 一个依赖：编号和版本下限（没写下限的是 `None`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dep<'a> {
    pub id: &'a str,
    pub min: Option<&'a str>,
}

/// 拆开索引里的一项：照第一个 `>=` 分成编号和下限，前后的空白不算。
pub fn split(raw: &str) -> Dep<'_> {
    match raw.split_once(">=") {
        Some((id, min)) => Dep {
            id: id.trim(),
            min: Some(min.trim()).filter(|m| !m.is_empty()),
        },
        None => Dep {
            id: raw.trim(),
            min: None,
        },
    }
}

/// 版本 `a` 比 `b` 小：照数字一段段比（`0.1.10` 比 `0.1.9` 大），后面带的字（`-rc.1`）只比前面的数字。
pub fn below(a: &str, b: &str) -> bool {
    let parts = |v: &str| -> Vec<u64> {
        v.split(|c: char| !c.is_ascii_digit())
            .filter(|s| !s.is_empty())
            .map(|s| s.parse().unwrap_or(u64::MAX))
            .collect()
    };
    let (x, y) = (parts(a), parts(b));
    for i in 0..x.len().max(y.len()) {
        let (p, q) = (
            x.get(i).copied().unwrap_or(0),
            y.get(i).copied().unwrap_or(0),
        );
        if p != q {
            return p < q;
        }
    }
    false
}

/// 一个依赖在这台机器上怎样。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    /// 装着、版本够。
    Ok,
    /// 这个软件还没装：依赖没装，会一起装。
    Install,
    /// 这个软件还没装：依赖装着、版本不够，会一起升（`to` 是软件源里那一份）。
    Upgrade { have: String, to: String },
    /// 这个软件装着：依赖没装（软件包页写「缺少依赖」的那种）。
    Missing,
    /// 这个软件装着：依赖版本不够。
    Old { have: String },
}

impl State {
    /// 装着却缺的：警示色。
    pub fn wrong(&self) -> bool {
        matches!(self, State::Missing | State::Old { .. })
    }
}

impl Store {
    /// 依赖、推荐这类编号照名字写（装着的、软件源里的找得到名字的），带版本下限的接「 >=版本」。
    pub fn shown_name(&self, raw: &str) -> String {
        let dep = split(raw);
        let name = self
            .remote(dep.id)
            .map(|p| p.name.clone())
            .or_else(|| self.local(dep.id).map(|p| p.name.clone()))
            .unwrap_or_else(|| dep.id.to_string());
        match dep.min {
            Some(min) => format!("{name} >={min}"),
            None => name,
        }
    }

    /// 依赖 `raw` 在这台机器上怎样；`mine` 是这个软件自己装着。装着的版本先照「已安装」那份，再照软件源里记的 `installed`。
    pub fn depend_state(&self, raw: &str, mine: bool) -> State {
        let dep = split(raw);
        let have = self
            .local(dep.id)
            .filter(|p| !p.removed)
            .map(|p| p.version.clone())
            .or_else(|| self.remote(dep.id).and_then(|p| p.installed.clone()));
        let Some(have) = have else {
            return if mine { State::Missing } else { State::Install };
        };
        match dep.min {
            Some(min) if !have.is_empty() && below(&have, min) => {
                if mine {
                    State::Old { have }
                } else {
                    let to = self
                        .remote(dep.id)
                        .map_or_else(|| min.to_string(), |p| p.version.clone());
                    State::Upgrade { have, to }
                }
            }
            _ => State::Ok,
        }
    }

    /// 装、看一眼被拒了写什么：缺依赖的（`depends_missing`）照 `data.missing` 换成名字（带下限的接「>=版本」）：核心的原话只说「缺少依赖的
    /// 软件包」，不说缺哪几个（2026-12-04 主人选的）；别的照核心的原话。
    pub fn refused(
        &self,
        refusal: &crate::core::Refusal,
        words: &super::texts::StoreTexts,
    ) -> String {
        let missing: Vec<String> = refusal.data["missing"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|m| m.as_str().map(|m| self.shown_name(m)))
            .collect();
        if refusal.reason.as_deref() != Some("depends_missing") || missing.is_empty() {
            return refusal.message.clone();
        }
        let sep = super::texts::StoreTexts::say(&words.values, "sep");
        super::texts::StoreTexts::say(&words.values, "missing_depends")
            .replace("{names}", &missing.join(&sep))
    }

    /// 软件源里依赖 `id` 的（反查 `depends`），照列表的先后交回编号；装没装都算。
    pub fn required_by(&self, id: &str) -> Vec<String> {
        match &self.source {
            super::Listing::Got(list) => list
                .iter()
                .filter(|p| p.id != id && p.depends.iter().any(|d| split(d).id == id))
                .map(|p| p.id.clone())
                .collect(),
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests;
