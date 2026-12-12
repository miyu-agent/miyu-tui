//! 会话列表的状态（蓝图 `tui.md`「会话列表 `/sessions`」第 1–3 条）：核心交回的会话、打的字、选中哪一个、按过一次
//! `Ctrl+D` 的是哪一个。排序、筛选在这里，画在 `ui/session_list.rs`。

use crate::core::{SessionInfo, session_order_key};

/// 会话列表。
#[derive(Debug, Default)]
pub struct SessionList {
    /// 核心交回的，照它的先后（新的在前）。
    pub all: Vec<SessionInfo>,
    /// 打的字：筛标题、短编号。
    pub query: String,
    /// 按键模式是 Vim 时按了 `/`、正在打搜索的字（`list_search.rs`）。
    pub typing: bool,
    /// 选中对得上的第几个。
    pub selected: usize,
    /// 按过一次 `Ctrl+D`：再按一次才删这几个（第 2 条）。
    pub armed: Option<Vec<String>>,
    /// 空格勾上的（第 2 条）。
    pub ticked: Vec<String>,
    /// 核心交回来了：没交回来之前框里写「正在读」。
    pub loaded: bool,
    /// 鼠标钉住的露出的那一段（悬停不挪列表，滚轮挪），按键放开（照输入历史列表，`menu::top`）。
    pub pinned: Option<usize>,
    /// 正在用的会话：永远排在最上面（2026-10-18 项目主人：都在跑的时候看不出哪个是当前的）。
    pub current: Option<String>,
    /// 列进来的场所会话的组名（核心 VL-1）：包编号 → `package.list` 里它的 `connection.sessions`，标题后面那一格写它。
    pub groups: std::collections::HashMap<String, String>,
    /// `/sessions 名字` 带的那个词：列表到齐后认得出唯一一个就直接切，不然放进搜索框。
    pub want: Option<String>,
}

impl SessionList {
    /// 对得上的，照先后：正在用的最上面，置顶的接着，别的照人最后一次发话，新的在前，没人说过话的照开的时刻（第 3 条子条，
    /// 2026-11-16 项目主人，`core/spoken.rs`）；都没有的照核心交回的先后。存档排在别的后面（第 3 条子条，排期第 38 条）。
    pub fn matches(&self) -> Vec<&SessionInfo> {
        let mut found: Vec<(usize, &SessionInfo)> = self.all.iter().enumerate().collect();
        let current = |s: &SessionInfo| self.current.as_deref() == Some(s.session.as_str());
        found.sort_by(|(i, a), (j, b)| {
            current(b)
                .cmp(&current(a))
                .then(a.archived.cmp(&b.archived))
                .then(b.pinned.cmp(&a.pinned))
                .then(session_order_key(b).cmp(&session_order_key(a)))
                .then(i.cmp(j))
        });
        // 打了字的：模糊搜索标题（没标题的照预览）、短编号，越像的越前，一样像的照上面的先后（`fuzzy.rs`）。
        let shorts: Vec<String> = found.iter().map(|(_, s)| short(&s.session)).collect();
        let found: Vec<(&SessionInfo, &String)> =
            found.into_iter().map(|(_, s)| s).zip(&shorts).collect();
        crate::fuzzy::rank(&self.query, found, |(s, id)| {
            vec![s.name().unwrap_or_default(), id.as_str()]
        })
        .into_iter()
        .map(|(s, _)| s)
        .collect()
    }

    /// 选中的那一个。
    pub fn picked(&self) -> Option<&SessionInfo> {
        self.matches().get(self.selected).copied()
    }

    /// `/sessions 名字` 认得出唯一一个的：至少 4 字符的编号/短编号前缀先试，没有再照标题、预览、短编号模糊搜；
    /// 恰好对上一个交回它，零个或多个交回 `None`。
    pub fn only(&self, word: &str) -> Option<&SessionInfo> {
        let want = word.trim().to_lowercase();
        if want.is_empty() {
            return None;
        }
        if want.len() >= 4 {
            let by_id: Vec<&SessionInfo> = self
                .all
                .iter()
                .filter(|s| {
                    let full = s.session.to_lowercase();
                    let tail = short(&s.session).to_lowercase();
                    full.starts_with(&want) || tail.starts_with(&want)
                })
                .collect();
            if by_id.len() == 1 {
                return Some(by_id[0]);
            }
        }
        let shorts: Vec<String> = self.all.iter().map(|s| short(&s.session)).collect();
        let pairs: Vec<(&SessionInfo, &String)> = self.all.iter().zip(&shorts).collect();
        let ranked = crate::fuzzy::rank(&want, pairs, |(s, id)| {
            vec![s.name().unwrap_or_default(), id.as_str()]
        });
        (ranked.len() == 1).then(|| ranked[0].0)
    }

    /// 选中的那一个能勾、能删：只读列进来的场所会话（核心 VL-1，不带 `operable`）不能。
    fn picked_local(&self) -> Option<&SessionInfo> {
        self.picked().filter(|s| !s.view_only())
    }

    /// 核心交回了新的一份：选中的照旧停在同一个会话上（置顶、删了以后重读）。
    pub fn replace(&mut self, all: Vec<SessionInfo>) {
        let was = self.picked().map(|s| s.session.clone());
        self.all = all;
        self.loaded = true;
        let found = self.matches();
        self.selected = was
            .and_then(|w| found.iter().position(|s| s.session == w))
            .unwrap_or(self.selected)
            .min(found.len().saturating_sub(1));
    }

    /// 往上、往下挪一个，到头停。
    pub fn step(&mut self, down: bool) {
        let last = self.matches().len().saturating_sub(1);
        self.selected = if down {
            (self.selected + 1).min(last)
        } else {
            self.selected.saturating_sub(1)
        };
        self.armed = None;
        self.pinned = None;
    }

    /// 空格：勾上选中的那个，勾过的取消（正在用的也能勾，2026-11-02 项目主人；只读列进来的场所会话勾不上）。
    pub fn tick(&mut self) {
        let Some(id) = self.picked_local().map(|s| s.session.clone()) else {
            return;
        };
        self.armed = None;
        match self.ticked.iter().position(|t| *t == id) {
            Some(at) => {
                self.ticked.remove(at);
            }
            None => self.ticked.push(id),
        }
    }

    /// `Ctrl+A`：勾上对得上的全部（连正在用的，不连只读列进来的场所会话）；全都勾着时全部取消。
    pub fn tick_all(&mut self) {
        let found = self.matches().into_iter();
        let local = found.filter(|s| !s.view_only());
        let all: Vec<String> = local.map(|s| s.session.clone()).collect();
        self.armed = None;
        if all.iter().all(|s| self.ticked.contains(s)) {
            self.ticked.retain(|s| !all.contains(s));
        } else {
            for s in all {
                if !self.ticked.contains(&s) {
                    self.ticked.push(s);
                }
            }
        }
    }

    /// `Ctrl+D` 要删的：勾了的全部（照列表的先后），没勾的是选中的那一个；只读列进来的场所会话不删（核心拒）。
    pub fn doomed(&self) -> Vec<String> {
        let picked = self.picked_local().map(|s| s.session.clone());
        let ids: Vec<String> = if self.ticked.is_empty() {
            picked.into_iter().collect()
        } else {
            self.matches()
                .iter()
                .map(|s| s.session.clone())
                .filter(|s| self.ticked.contains(s))
                .collect()
        };
        ids
    }

    /// 删了正在用的以后切到哪个：剩下的里最近有动静的（没有动静时刻的排后面），不切到列进来的场所会话（只能看）；一个都
    /// 不剩的是 `None`。
    pub fn next_after(&self, gone: &[String]) -> Option<String> {
        self.all
            .iter()
            .filter(|s| !gone.contains(&s.session) && s.listed_by.is_none())
            .max_by_key(|s| s.last_active)
            .map(|s| s.session.clone())
    }

    /// 删掉了这几个：选中的停在原来的位置，下面那个补上来（2026-10-01 项目主人：原来跳回第一个）。
    pub fn remove(&mut self, gone: &[String]) {
        self.all.retain(|s| !gone.contains(&s.session));
        self.ticked.retain(|s| !gone.contains(s));
        self.armed = None;
        self.selected = self.selected.min(self.matches().len().saturating_sub(1));
    }

    /// 打了字、删了字：回到第一个。
    pub fn typed(&mut self, query: String) {
        self.query = query;
        self.selected = 0;
        self.armed = None;
        self.pinned = None;
    }
}

/// 写得像会话编号：至少 8 个字符，只有十六进制数字和 `-`（整个编号、短编号都认；`j10`、`parent` 不算）。
pub fn looks_like_session(text: &str) -> bool {
    text.len() >= 8 && text.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

/// 短编号：整个编号的最后 8 个字符（核心 C-1 定的，侧边栏、列表、她看到的都是这个）。
pub fn short(session: &str) -> String {
    let skip = session.chars().count().saturating_sub(8);
    session.chars().skip(skip).collect()
}

#[cfg(test)]
mod tests;
