//! `/model` 框的状态（蓝图 `tui.md`「配置与模型」第 1 条）：核心交回的一行行、打的字、选中哪一个。筛选在这里，画在
//! `ui/model_list.rs`。

use crate::core::Choice;

/// `/model` 框。
#[derive(Debug, Default)]
pub struct ModelList {
    /// 核心交回的，照它排好的先后（挡位、池、模型）。
    pub all: Vec<Choice>,
    /// 打的字：筛名字和引用。
    pub query: String,
    /// 按键模式是 Vim 时按了 `/`、正在打搜索的字（`list_search.rs`）。
    pub typing: bool,
    /// 选中对得上的第几个。
    pub selected: usize,
    /// 核心交回来了：没交回来之前框里写「正在读」。
    pub loaded: bool,
    /// 鼠标钉住的露出的那一段（照会话列表）。
    pub pinned: Option<usize>,
    /// 上一帧从第几个露起：选中的碰到上下边才挪（`menu::edge`，2026-10-27 项目主人）。
    pub top: std::cell::Cell<usize>,
    /// `/model 名字` 带的那个词：核心交回来以后照它直接换，认不出唯一一个的放进搜索（2026-12-05 照 LiteMiyu）。
    pub want: Option<String>,
}

impl ModelList {
    /// 对得上的：模糊搜索名字和引用（`fuzzy.rs`），越像的越前，没打字的照原来的先后。
    pub fn matches(&self) -> Vec<&Choice> {
        crate::fuzzy::rank(&self.query, self.all.iter().collect(), |c| {
            vec![c.name.as_str(), c.reference.as_str()]
        })
    }

    /// 选中的那一个。
    pub fn picked(&self) -> Option<&Choice> {
        self.matches().get(self.selected).copied()
    }

    /// 核心交回了：选中正在用的那个（`current` 是会话现在用的引用），没有的停在第一个。
    pub fn replace(&mut self, all: Vec<Choice>, current: Option<&str>) {
        self.all = all;
        self.loaded = true;
        self.selected = self
            .matches()
            .iter()
            .position(|c| Some(c.reference.as_str()) == current)
            .unwrap_or(0);
    }

    /// 往上、往下挪一个，到头停。
    pub fn step(&mut self, down: bool) {
        let last = self.matches().len().saturating_sub(1);
        self.selected = if down {
            (self.selected + 1).min(last)
        } else {
            self.selected.saturating_sub(1)
        };
        self.pinned = None;
    }

    /// `/model 名字`：这个词认得出的唯一一个。先认整个对上的（名字、引用、引用里模型那一截、池的编号，不分大小写），
    /// 好几个整个对上的不算；没有整个对上的照模糊搜索（同打字筛），只剩一个的才算。
    pub fn only(&self, word: &str) -> Option<&Choice> {
        let word = word.trim().to_lowercase();
        if word.is_empty() {
            return None;
        }
        let exact: Vec<&Choice> = self
            .all
            .iter()
            .filter(|c| {
                let reference = c.reference.to_lowercase();
                c.name.to_lowercase() == word
                    || reference == word
                    || reference.rsplit('/').next() == Some(word.as_str())
                    || reference.trim_start_matches('@') == word
            })
            .collect();
        match exact.len() {
            1 => return exact.first().copied(),
            0 => {}
            _ => return None,
        }
        let fuzzy = crate::fuzzy::rank(&word, self.all.iter().collect(), |c| {
            vec![c.name.as_str(), c.reference.as_str()]
        });
        match fuzzy.as_slice() {
            [one] => Some(one),
            _ => None,
        }
    }

    /// 打了字、删了字：回到第一个。
    pub fn typed(&mut self, query: String) {
        self.query = query;
        self.selected = 0;
        self.pinned = None;
    }
}

#[cfg(test)]
mod tests {
    use super::ModelList;
    use crate::core::{Choice, ChoiceState};

    fn choice(reference: &str, name: &str) -> Choice {
        Choice {
            reference: reference.into(),
            name: name.into(),
            detail: String::new(),
            state: ChoiceState::Ok,
        }
    }

    /// `/model 名字`（2026-12-05 照 LiteMiyu）：整个对上的唯一一个；模型那一截、池的编号也算；好几个整个对上的、
    /// 模糊搜索剩好几个的、一个都对不上的都不算（开框放进搜索）。
    #[test]
    fn a_word_picks_the_one_model_it_names_and_nothing_when_unclear() {
        let list = ModelList {
            all: vec![
                choice("@flagship", "@旗舰池"),
                choice("dev/opus-4", "Opus 4"),
                choice("dev/sonnet-4", "Sonnet 4"),
                choice("other/sonnet-4", "Sonnet 4"),
            ],
            ..ModelList::default()
        };
        let pick = |w: &str| list.only(w).map(|c| c.reference.clone());
        assert_eq!(pick("opus 4"), Some("dev/opus-4".into()), "名字不分大小写");
        assert_eq!(
            pick("opus-4"),
            Some("dev/opus-4".into()),
            "引用里模型那一截"
        );
        assert_eq!(pick("flagship"), Some("@flagship".into()), "池的编号不带 @");
        assert_eq!(pick("@旗舰池"), Some("@flagship".into()));
        assert_eq!(pick("opu"), Some("dev/opus-4".into()), "模糊搜索只剩一个");
        assert_eq!(pick("sonnet-4"), None, "两家都有，整个对上好几个");
        assert_eq!(pick("son"), None, "模糊搜索剩好几个");
        assert_eq!(pick("gpt"), None);
        assert_eq!(pick("  "), None);
    }

    #[test]
    fn it_opens_on_the_model_in_use_and_filters_by_name_or_reference() {
        let mut list = ModelList::default();
        list.replace(
            vec![
                choice("standard", "standard"),
                choice("@duo", "@duo"),
                choice("dev/m1", "Flash"),
            ],
            Some("@duo"),
        );
        assert_eq!(list.picked().unwrap().reference, "@duo", "选中正在用的");
        list.typed("flash".into());
        assert_eq!(list.matches().len(), 1);
        list.typed("dev/".into());
        assert_eq!(list.picked().unwrap().reference, "dev/m1", "引用也算");
    }
}
