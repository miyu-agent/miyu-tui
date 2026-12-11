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
mod tests {
    use super::{SessionList, short};
    use crate::core::SessionInfo;

    fn info(session: &str, title: Option<&str>, pinned: bool, active: Option<&str>) -> SessionInfo {
        SessionInfo {
            session: session.into(),
            title: title.map(str::to_string),
            named: false,
            pinned,
            cwd: None,
            busy: false,
            last_active: active.map(|a| a.parse().unwrap()),
            preview: None,
            persona: None,
            preset: None,
            tokens: 0,
            context: None,
            terminal: false,
            waiting: false,
            viewed: false,
            archived: false,
            last_spoken: None,
            listed_by: None,
            operable: false,
        }
    }

    fn order(list: &SessionList) -> Vec<&str> {
        list.matches().iter().map(|s| s.session.as_str()).collect()
    }

    #[test]
    fn pinned_come_first_then_the_latest_spoken_then_the_core_order() {
        let mut list = SessionList::default();
        list.replace(vec![
            info("0000-aaaaaaaa", Some("新的"), false, None),
            info("0000-bbbbbbbb", Some("旧的"), false, None),
            info("0000-cccccccc", Some("置顶"), true, None),
        ]);
        assert_eq!(
            order(&list),
            ["0000-cccccccc", "0000-aaaaaaaa", "0000-bbbbbbbb"]
        );
        let spoke = |session: &str, at: &str| SessionInfo {
            last_spoken: Some(at.parse().unwrap()),
            ..info(session, None, false, Some(at))
        };
        list.replace(vec![
            spoke("0000-aaaaaaaa", "2026-10-01T08:00:00Z"),
            spoke("0000-bbbbbbbb", "2026-10-01T09:00:00Z"),
        ]);
        assert_eq!(
            order(&list),
            ["0000-bbbbbbbb", "0000-aaaaaaaa"],
            "照人最后一次发话（2026-11-16 项目主人）"
        );
        // 正在用的永远最上面，置顶的、人发过话的都排在它后面（2026-10-18 项目主人）。
        list.current = Some("0000-aaaaaaaa".into());
        list.replace(vec![
            spoke("0000-aaaaaaaa", "2026-10-01T08:00:00Z"),
            spoke("0000-bbbbbbbb", "2026-10-01T09:00:00Z"),
            info("0000-cccccccc", None, true, None),
        ]);
        assert_eq!(
            order(&list),
            ["0000-aaaaaaaa", "0000-cccccccc", "0000-bbbbbbbb"]
        );
    }

    #[test]
    fn the_rest_follow_when_a_person_last_spoke_not_the_latest_activity() {
        // 2026-11-16 项目主人：循环、定时任务这些没人说话的轮不挪；没人说过话的照开的时刻（编号是 UUIDv7）。
        let spoke = |session: &str, spoken: &str, active: &str| SessionInfo {
            last_spoken: Some(spoken.parse().unwrap()),
            ..info(session, None, false, Some(active))
        };
        let mut list = SessionList::default();
        list.replace(vec![
            spoke(
                "0000-aaaaaaaa",
                "2026-11-16T01:00:00Z",
                "2026-11-16T09:00:00Z",
            ),
            spoke(
                "0000-bbbbbbbb",
                "2026-11-16T03:00:00Z",
                "2026-11-16T03:00:00Z",
            ),
            info(
                "019a8b2c-3d4e-7f00-8000-cccccccccccc",
                None,
                false,
                Some("2026-11-16T10:00:00Z"),
            ),
            spoke(
                "0000-dddddddd",
                "2026-11-16T02:00:00Z",
                "2026-11-16T02:00:00Z",
            ),
        ]);
        assert_eq!(
            order(&list),
            [
                "0000-bbbbbbbb",
                "0000-dddddddd",
                "0000-aaaaaaaa",
                "019a8b2c-3d4e-7f00-8000-cccccccccccc"
            ],
            "开在 2025 年、没人说过话的排在最后"
        );
    }

    #[test]
    fn archives_come_after_every_other_session_even_pinned_but_not_the_current_one() {
        // 排期第 38 条（核心设计 58 第三节第 4 条）：存档单独一段，排在别的会话后面。
        let archive = |session: &str, pinned: bool, active: &str| SessionInfo {
            archived: true,
            ..info(session, None, pinned, Some(active))
        };
        let mut list = SessionList::default();
        list.replace(vec![
            archive("0000-aaaaaaaa", true, "2026-10-01T10:00:00Z"),
            info("0000-bbbbbbbb", None, false, Some("2026-10-01T08:00:00Z")),
            archive("0000-cccccccc", false, "2026-10-01T11:00:00Z"),
            info("0000-dddddddd", None, true, None),
        ]);
        assert_eq!(
            order(&list),
            [
                "0000-dddddddd",
                "0000-bbbbbbbb",
                "0000-aaaaaaaa",
                "0000-cccccccc"
            ]
        );
        list.current = Some("0000-cccccccc".into());
        list.replace(list.all.clone());
        assert_eq!(order(&list)[0], "0000-cccccccc", "正在看的存档照旧最上面");
    }

    #[test]
    fn ticked_ones_are_deleted_together_and_the_pick_stays_where_it_was() {
        // 2026-10-01 项目主人：删完光标跳回第一个、不能批量删。
        let mut list = SessionList::default();
        list.replace(vec![
            info("0000-aaaaaaaa", Some("一"), false, None),
            info("0000-bbbbbbbb", Some("二"), false, None),
            info("0000-cccccccc", Some("三"), false, None),
            info("0000-dddddddd", Some("四"), false, None),
        ]);
        list.step(true);
        assert_eq!(list.doomed(), ["0000-bbbbbbbb"], "没勾的删选中的");
        list.tick();
        list.step(true);
        list.tick();
        assert_eq!(
            list.doomed(),
            ["0000-bbbbbbbb", "0000-cccccccc"],
            "勾了的全删"
        );
        list.tick();
        assert_eq!(list.doomed(), ["0000-bbbbbbbb"], "再按取消");
        list.step(false);
        list.step(false);
        list.tick();
        assert_eq!(
            list.doomed(),
            ["0000-aaaaaaaa", "0000-bbbbbbbb"],
            "正在用的也能勾（2026-11-02 项目主人）"
        );
        list.tick();
        list.step(true);
        list.remove(&["0000-bbbbbbbb".to_string()]);
        assert_eq!(
            list.picked().unwrap().session,
            "0000-cccccccc",
            "停在原来的位置，下面那个补上来"
        );
        assert!(list.ticked.is_empty());
        list.step(true);
        list.step(true);
        list.remove(&["0000-dddddddd".to_string()]);
        assert_eq!(
            list.picked().unwrap().session,
            "0000-cccccccc",
            "删的是最后一个：停在新的最后一个"
        );
    }

    #[test]
    fn ctrl_a_ticks_every_match_and_again_clears() {
        // 2026-10-01 项目主人：做 Ctrl+A 全选（有 222 个未命名会话要删）。
        let mut list = SessionList::default();
        list.replace(vec![
            info("0000-aaaaaaaa", Some("一"), false, None),
            info("0000-bbbbbbbb", None, false, None),
            info("0000-cccccccc", None, false, None),
        ]);
        list.typed("cccc".into());
        list.tick_all();
        assert_eq!(list.ticked, ["0000-cccccccc"], "只勾对得上的");
        list.typed(String::new());
        list.tick_all();
        assert_eq!(
            list.doomed(),
            ["0000-aaaaaaaa", "0000-bbbbbbbb", "0000-cccccccc"],
            "连正在用的一起勾（2026-11-02 项目主人）"
        );
        list.tick_all();
        assert!(list.ticked.is_empty(), "全都勾着：全部取消");
    }

    #[test]
    fn typing_filters_titles_and_short_ids_and_the_pick_follows_its_session() {
        let mut list = SessionList::default();
        list.replace(vec![
            info("0000-aaaaaaaa", Some("回文函数"), false, None),
            info("0000-bbbbbbbb", Some("Rust 宏"), false, None),
        ]);
        list.typed("rust".into());
        assert_eq!(order(&list), ["0000-bbbbbbbb"], "不分大小写");
        list.typed("aaaa".into());
        assert_eq!(order(&list), ["0000-aaaaaaaa"], "短编号也算");
        list.typed(String::new());
        list.step(true);
        assert_eq!(list.picked().unwrap().session, "0000-bbbbbbbb");
        // 重读以后（置顶了、删了一个）选中的还是它。
        list.replace(vec![
            info("0000-bbbbbbbb", Some("Rust 宏"), true, None),
            info("0000-aaaaaaaa", Some("回文函数"), false, None),
        ]);
        assert_eq!(list.picked().unwrap().session, "0000-bbbbbbbb");
        assert_eq!(short("0192f3a0-1111-7abc-8def-001122334455"), "22334455");
    }

    #[test]
    fn deleting_the_current_one_moves_to_the_latest_of_the_rest() {
        // 2026-11-02 项目主人：删当前会话切到最近的那个；全删光了进空会话（`None`，开新会话）。
        let mut list = SessionList::default();
        list.replace(vec![
            info("0000-aaaaaaaa", None, false, Some("2026-11-02T08:00:00Z")),
            info("0000-bbbbbbbb", None, false, Some("2026-11-02T09:00:00Z")),
            info("0000-cccccccc", None, true, Some("2026-11-02T07:00:00Z")),
        ]);
        let gone = |ids: &[&str]| ids.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            list.next_after(&gone(&["0000-aaaaaaaa"])).as_deref(),
            Some("0000-bbbbbbbb"),
            "最近有动静的，不管置顶"
        );
        assert_eq!(
            list.next_after(&gone(&["0000-aaaaaaaa", "0000-bbbbbbbb", "0000-cccccccc"])),
            None
        );
    }

    /// 核心 VL-1：列进来的场所会话只能看（核心拒删除）：删了正在用的不切到它，勾不上它，`Ctrl+D` 不带它。
    #[test]
    fn listed_venue_sessions_are_neither_picked_nor_ticked_nor_deleted() {
        let mut list = SessionList::default();
        let voice = SessionInfo {
            listed_by: Some("voice-assistant".into()),
            ..info(
                "voice:private:owner",
                None,
                false,
                Some("2026-12-11T09:00:00Z"),
            )
        };
        list.replace(vec![
            voice,
            info("0000-aaaaaaaa", None, false, Some("2026-12-10T09:00:00Z")),
            info("0000-bbbbbbbb", None, false, Some("2026-12-09T09:00:00Z")),
        ]);
        let gone = ["0000-aaaaaaaa".to_string()];
        assert_eq!(list.next_after(&gone).as_deref(), Some("0000-bbbbbbbb"));
        assert_eq!(list.picked().unwrap().session, "voice:private:owner");
        list.tick();
        assert!(list.ticked.is_empty(), "勾不上");
        assert!(list.doomed().is_empty(), "选中它按 Ctrl+D 不删");
        list.tick_all();
        assert_eq!(list.ticked, ["0000-aaaaaaaa", "0000-bbbbbbbb"]);
        assert_eq!(list.doomed(), ["0000-aaaaaaaa", "0000-bbbbbbbb"]);
    }

    /// 核心 VL-1 补：能操作的那个（`operable`）照本机会话勾、删；删了正在用的照旧不切到它。
    #[test]
    fn an_operable_venue_session_can_be_ticked_and_deleted_but_is_not_picked() {
        let mut list = SessionList::default();
        let voice = SessionInfo {
            listed_by: Some("voice-assistant".into()),
            operable: true,
            ..info(
                "voice:private:owner",
                None,
                false,
                Some("2026-12-11T09:00:00Z"),
            )
        };
        list.replace(vec![
            voice,
            info("0000-aaaaaaaa", None, false, Some("2026-12-10T09:00:00Z")),
        ]);
        assert_eq!(list.doomed(), ["voice:private:owner"]);
        list.tick();
        assert_eq!(list.ticked, ["voice:private:owner"]);
        assert_eq!(list.next_after(&[]).as_deref(), Some("0000-aaaaaaaa"));
    }
}
