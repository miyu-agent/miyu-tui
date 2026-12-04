//! 「软件包」分三页：下载软件、已安装、软件后台（蓝图「配置页」第 43c 条，2026-10-30 项目主人照 shorin-pac 的样子提，
//! 2026-10-31 看了样板定）。这里是三页的状态：读来的列表、光标、筛的字、排序、勾选、正在问的和正在做的；按键在
//! `keys.rs`，先问再做的流程在 `flow.rs`，回应在 `answer.rs`，画在 `ui/settings/store/`。

pub mod access;
mod answer;
pub mod approve;
pub mod ask_view;
pub mod depends;
pub mod flow;
mod keys;
pub mod read;
pub mod remove;
pub mod sort;
mod sync;
pub mod texts;

use serde_json::Value;
use std::collections::{BTreeSet, HashMap, HashSet};

pub use answer::Ask;
pub use ask_view::AskView;
pub use flow::Flow;
pub use read::{Info, Local, Remote};
pub use sort::Sort;
pub use texts::StoreTexts;

/// 三页，从左到右。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    /// 下载软件：软件源里的全部。
    #[default]
    Source,
    /// 已安装：装着的全部。
    Installed,
    /// 软件后台：带后台页的。
    Backstage,
}

impl Tab {
    /// 三页的先后。
    pub const ALL: [Tab; 3] = [Tab::Source, Tab::Installed, Tab::Backstage];

    /// 第几页。
    pub fn index(self) -> usize {
        Self::ALL.iter().position(|t| *t == self).unwrap_or(0)
    }
}

/// 软件源读到哪了。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Listing {
    /// 还没要。
    #[default]
    Unasked,
    /// 要了、没回来。
    Loading,
    /// 拒了：拒绝的原话。
    Failed(String),
    /// 读到了。
    Got(Vec<Remote>),
}

/// 三页的状态。
#[derive(Debug, Default)]
pub struct Store {
    /// 在哪一页。
    pub tab: Tab,
    /// 三页各自的光标（列表里第几行）。
    pub at: [usize; 3],
    /// 三页各自从第几行露起（画的时候照光标挪）。
    pub top: [usize; 3],
    /// 「下载软件」筛的字。
    pub query: String,
    /// 正在打筛的字。
    pub typing: bool,
    /// 「下载软件」怎么排；`None` 照软件源给的先后。
    pub sort: Option<Sort>,
    /// 「下载软件」勾了的编号。
    pub picked: BTreeSet<String>,
    /// 软件源里的（`package.search`）。
    pub source: Listing,
    /// 核心照筛的字搜出来的（`package.search {query}`）：筛的字、搜出来的照核心给的先后。核心各种语言的名字、说明、来源仓库都认
    /// （核心 PK-10；2026-12-02 主人：搜 voice 搜不到「朗读」——原来只照当前语言的字筛）。
    pub searched: Option<(String, Vec<Remote>)>,
    /// 装着的（`package.list`）；还没读到的是 `None`。
    pub local: Option<Vec<Local>>,
    /// 能升级的：编号到新版本（`package.upgrades`）。
    pub upgrades: HashMap<String, String>,
    /// 要来的详情：（是不是软件源里的，编号）。
    pub infos: HashMap<(bool, String), Info>,
    /// 要过详情的，不重复要。
    pub asked: HashSet<(bool, String)>,
    /// 正在问、正在做的。
    pub flow: Option<Flow>,
    /// 问的时候预览块滚到哪（发布前第五批审查 T5-1）。
    pub ask: AskView,
    /// 卸载的弹窗停在第几个按钮（PK-5）：进卸载时回到「卸载」。
    pub button: usize,
    /// 装的时候各带的 `approve`（核心 PK-3 上）：编号到那一份，答「是」时照看一眼拼好，装到它时带上。
    pub approvals: HashMap<String, Value>,
    /// 做完重读以后光标停回去的那个包：（哪一页，编号）。
    pub keep: Option<(Tab, String)>,
    /// 要 App 在后台打开后台页的包：（编号，名字），App 拿走一次（`backstage.rs`）。
    pub web: Option<(String, String)>,
    /// 按了 `r`、软件源还在刷（`sync.rs`）：刷完以前再按不发。
    pub syncing: bool,
    /// 每个包的配置项的键和名字（照 `config.schema`，一行一样）：「已安装」筛的时候也认（联网搜索的键是 `net.*`）。
    pub keys: HashMap<String, String>,
}

/// 列表里的一行指的包：哪一页、第几个。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item<'a> {
    /// 软件源里的。
    Remote(&'a Remote),
    /// 装着的。
    Local(&'a Local),
}

impl Item<'_> {
    /// 编号。
    pub fn id(&self) -> &str {
        match self {
            Item::Remote(p) => &p.id,
            Item::Local(p) => &p.id,
        }
    }

    /// 名字。
    pub fn name(&self) -> &str {
        match self {
            Item::Remote(p) => &p.name,
            Item::Local(p) => &p.name,
        }
    }

    /// 接入方式的标签（[`access`]）。
    pub fn access(&self) -> &[&'static str] {
        match self {
            Item::Remote(p) => &p.access,
            Item::Local(p) => &p.access,
        }
    }
}

impl Store {
    /// 这一页列出来的，照列表的先后。
    pub fn rows(&self) -> Vec<Item<'_>> {
        self.rows_of(self.tab)
    }

    /// 某一页列出来的。
    pub fn rows_of(&self, tab: Tab) -> Vec<Item<'_>> {
        match tab {
            // 筛的字有核心搜出来的那一份：照它（不再照当前语言的字筛），照默认的照核心给的先后，另选了排法的照旧排；回来以前先照字筛着
            Tab::Source if self.searched_now().is_some() => {
                let list = self.searched_now().unwrap_or_default();
                sort::shown(list, self.sort, "")
                    .into_iter()
                    .map(|i| Item::Remote(&list[i]))
                    .collect()
            }
            Tab::Source => match &self.source {
                Listing::Got(list) => sort::shown(list, self.sort, &self.query)
                    .into_iter()
                    .map(|i| Item::Remote(&list[i]))
                    .collect(),
                _ => Vec::new(),
            },
            Tab::Installed => self.found().map(Item::Local).collect(),
            Tab::Backstage => self.found().filter(|p| p.page).map(Item::Local).collect(),
        }
    }

    /// 核心照现在筛的字搜出来的那一份；没有字、还没回来、字变了的是 `None`。
    pub fn searched_now(&self) -> Option<&[Remote]> {
        let query = self.query.trim();
        self.searched
            .as_ref()
            .filter(|(asked, _)| !query.is_empty() && asked == query)
            .map(|(_, list)| list.as_slice())
    }

    fn locals(&self) -> impl Iterator<Item = &Local> {
        self.local.iter().flatten()
    }

    /// 装着的里头对得上筛的字的：几个词每个都出现在名字、编号、说明、功能、配置项的键和名字里（同「下载软件」，`sort::hit`）。
    fn found(&self) -> impl Iterator<Item = &Local> {
        self.locals().filter(move |p| {
            let keys = self.keys.get(&p.id).map_or("", String::as_str);
            let hay = [&p.name, &p.id, &p.summary, &p.words]
                .map(String::as_str)
                .join("\n");
            let hay = format!("{hay}\n{keys}");
            sort::hit(&self.query, &hay)
        })
    }

    /// 读到清单了：记下每个包的配置项的键和名字（归哪个包照 `package`，没写的照组的编号，同包那一页）。
    pub fn note_keys(&mut self, schema: &super::schema::Schema) {
        self.keys.clear();
        for item in &schema.items {
            let owner = match item.package.as_str() {
                "" => item.group.as_str(),
                id => id,
            };
            // 英文名也认（核心 NS-1：中文界面搜 web 找得到「网络搜索」），项的、它那一组的。
            let english = [&item.key, &item.group].map(|k| schema.english.get(k.as_str()));
            let english = english.into_iter().flatten().map(String::as_str);
            let line = format!(
                "{}\n{}\n{}\n",
                item.key,
                item.name,
                english.collect::<Vec<_>>().join("\n")
            );
            self.keys
                .entry(owner.to_string())
                .or_default()
                .push_str(&line);
        }
    }

    /// 这一页的光标，挪进列表里。
    pub fn cursor(&self) -> usize {
        self.at[self.tab.index()].min(self.rows().len().saturating_sub(1))
    }

    /// 光标停的那一个。
    pub fn current(&self) -> Option<Item<'_>> {
        self.rows().get(self.cursor()).copied()
    }

    /// 光标挪到第 `n` 行（挪不出列表）。
    pub fn go(&mut self, n: usize) {
        let last = self.rows().len().saturating_sub(1);
        self.at[self.tab.index()] = n.min(last);
    }

    /// 换页：`ahead` 往右；到头停、不绕回去（同「供应商和模型」）。
    pub fn turn(&mut self, ahead: bool) {
        let i = self.tab.index();
        let to = if ahead { i + 1 } else { i.wrapping_sub(1) };
        if let Some(tab) = Tab::ALL.get(to) {
            self.tab = *tab;
            self.typing = false;
            // 筛的字跟着页走：换了页不带过去（三页都能筛以后，第 11 条）。
            self.query.clear();
        }
    }

    /// 装着的这一个（编号）。
    pub fn local(&self, id: &str) -> Option<&Local> {
        self.locals().find(|p| p.id == id)
    }

    /// 软件源里的这一个（编号）。
    pub fn remote(&self, id: &str) -> Option<&Remote> {
        match &self.source {
            Listing::Got(list) => list.iter().find(|p| p.id == id),
            _ => None,
        }
    }

    /// 光标停的那一个要不要去要详情：交回（是不是软件源里的，编号），要过的不再要。
    pub fn wants_info(&mut self) -> Option<(bool, String)> {
        if self.tab == Tab::Backstage {
            return None;
        }
        let key = (self.tab == Tab::Source, self.current()?.id().to_string());
        self.asked.insert(key.clone()).then_some(key)
    }

    /// 读到了新的列表：光标停回做完之前的那个包（它没了的停在原来那一格）。
    pub fn settle(&mut self) {
        let Some((tab, id)) = self.keep.clone() else {
            return;
        };
        if let Some(n) = self.rows_of(tab).iter().position(|r| r.id() == id) {
            self.at[tab.index()] = n;
            self.keep = None;
        }
    }

    /// 读到了新的软件源：排序换成能用的第一种（还在用的那一种能用就留着）。
    pub fn source_read(&mut self, list: Vec<Remote>) {
        let can = sort::available(&list);
        if !self.sort.is_some_and(|s| can.contains(&s)) {
            self.sort = can.first().copied();
        }
        self.source = Listing::Got(list);
        self.settle();
    }
}

#[cfg(test)]
mod tests;
