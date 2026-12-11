//! 列进来的场所会话（核心 VL-1，蓝图 `tui.md`「会话列表」第 1 条子条）：语音助手这类软件包声明了的平台上的会话也在会话列表
//! 里，带 `listed_by`。不带 `operable` 的人在这边只能看：改名、删除、置顶不找核心（核心回 `session_not_found`），当场说「这个
//! 会话只能看」；带的照本机会话办。组名照软件包列表记下，会话列表照它写。

use std::collections::HashMap;

use super::App;
use crate::core::PackageEntry;

impl App {
    /// `session` 只能看（列进来、不带 `operable`）：弹「这个会话只能看」，交回 `true`（调用的那一下不再发给核心）。
    pub(super) fn refuse_view_only(&mut self, session: Option<String>) -> bool {
        let listed = session.is_some_and(|s| self.talk.view_only_session(&s));
        if listed {
            let note = self.config.text.sessions.view_only.clone();
            self.hint(note, false);
        }
        listed
    }

    /// 软件包列表到了：记下每个包给它列进来的场所会话起的组名，开着的会话列表跟着换。
    pub(super) fn note_listed_groups(&mut self, packages: &[PackageEntry]) {
        let groups: HashMap<String, String> = packages
            .iter()
            .filter_map(|p| Some((p.id.clone(), p.sessions.clone()?)))
            .collect();
        if let Some(list) = self.boxes.session_list.as_mut() {
            list.groups.clone_from(&groups);
        }
        self.talk.listed_groups = groups;
    }
}
