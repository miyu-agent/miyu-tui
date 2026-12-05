//! `/model`：换这个会话的模型（蓝图 `tui.md`「配置与模型」第 1 条，核心 8-10）。开框时向核心要一次 `model.list`；打字筛（Vim
//! 按键模式下先按 `/`，`list_search.rs`），
//! `↑` `↓` 选，`Enter` 交给核心换（下一个回合开始生效）并设成新会话的默认，`Ctrl+S`（Vim 没在搜时 `s`）只换这个会话
//! （2026-12-05 照 LiteMiyu）；冷却中的、没有 key 的不换、提示为什么；`Esc` 关。鼠标悬停选中、点一下等于 `Enter`，滚轮滚
//! （照会话列表）。`/model 名字` 认得出唯一一个的直接换，不开框。

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseEvent, MouseEventKind};
use ratatui::layout::Position;

use super::{App, Panel};
use crate::core::{Choice, Command};
use crate::list_search::{self, Step};
use crate::model_list::ModelList;

impl App {
    /// 开框，向核心要一行行；`word` 是 `/model 名字` 带的那个词（交回来以后照它直接换）。
    pub(super) fn open_models(&mut self, word: Option<&str>) {
        if !self.reachable() {
            return;
        }
        let want = word
            .map(str::trim)
            .filter(|w| !w.is_empty())
            .map(str::to_string);
        self.boxes.model_list = Some(ModelList {
            want,
            ..ModelList::default()
        });
        self.boxes.panel = Some(Panel::Models);
        self.link.core.send(Command::ListChoices);
    }

    /// 核心交回了一行行。
    pub(super) fn models_listed(&mut self, mut all: Vec<Choice>) {
        // 固定的三个池写给人看的名字 `@旗舰池`（`pools.rs`；2026-11-09 项目主人：写 `@旗舰池`，不写 `@flagship`）。编号不带 `@`
        // 接在暗色那一截前面：`flagship · pin · 1`（同一天验收时项目主人：「id 还是要加上」）。筛的时候照旧认引用。
        let names = &self.config.text.settings.pool_names;
        for choice in &mut all {
            if let Some(name) = crate::pools::label(&choice.reference, names) {
                let id = choice.reference.trim_start_matches('@');
                choice.detail = format!("{id}{}{}", crate::sheet::sep(), choice.detail);
                choice.name = name;
            }
        }
        let current = self.talk.transcript.current_ref();
        if let Some(list) = &mut self.boxes.model_list {
            // 后台变了再要来的（核心 V-26）：光标留在原来那一行，不停回正在用的那个。
            let kept = list
                .loaded
                .then(|| list.picked().map(|c| c.reference.clone()))
                .flatten();
            list.replace(all, kept.or(current).as_deref());
        }
        // `/model 名字`：认得出唯一一个的直接换（同 `Enter`，也写默认）；认不出的留着框，这个词放进搜索。
        let Some(list) = self.boxes.model_list.as_mut() else {
            return;
        };
        let Some(want) = list.want.take() else {
            return;
        };
        match list.only(&want).cloned() {
            Some(choice) => self.choose_model(&choice, true),
            None => list.typed(want),
        }
    }

    /// 框开着时的按键。
    pub(super) fn models_key(&mut self, key: KeyEvent) {
        let vim = self.config.layout.vim;
        let Some(list) = self.boxes.model_list.as_mut() else {
            self.boxes.panel = None;
            return;
        };
        // 只换这个会话、不动默认：`Ctrl+S`，Vim 没在打搜索的字时也认 `s`（2026-12-05 照 LiteMiyu）。
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let only = key.code == KeyCode::Char('s') && (ctrl || (vim && !list.typing));
        if only {
            if let Some(choice) = list.picked().cloned() {
                self.choose_model(&choice, false);
            }
            return;
        }
        match list_search::key(vim, &mut list.typing, &list.query, key) {
            Step::Query(query) => return list.typed(query),
            Step::Kept => return,
            Step::Pass => {}
        }
        match key.code {
            KeyCode::Esc => self.close_models(),
            KeyCode::Up => list.step(false),
            KeyCode::Down => list.step(true),
            KeyCode::Enter => {
                if let Some(choice) = list.picked().cloned() {
                    self.choose_model(&choice, true);
                }
            }
            _ => {}
        }
    }

    /// 鼠标在框上：悬停选中，点一下换，滚轮挪露出的那一段；交回归不归它。
    pub(super) fn models_mouse(&mut self, mouse: MouseEvent, at: Position) -> bool {
        if self.boxes.panel != Some(Panel::Models) || !self.screen.areas.menu.contains(at) {
            return false;
        }
        let rows = self.config.layout.session_rows.max(1);
        let by = match mouse.kind {
            MouseEventKind::ScrollUp => -1,
            MouseEventKind::ScrollDown => 1,
            _ => 0,
        };
        let row =
            at.y.checked_sub(self.screen.areas.menu_text.y)
                .map(usize::from);
        let index = row.and_then(|row| self.screen.panel_rows.get(row).copied().flatten());
        let inside = self.screen.areas.menu_text.contains(at);
        let Some(list) = self.boxes.model_list.as_mut() else {
            return true;
        };
        let count = list.matches().len();
        if by != 0 {
            // 从现在露出的那一段起挪（`menu::edge` 记着的）。
            list.pinned = list.pinned.or(Some(list.top.get()));
            crate::menu::pin(list.selected, &mut list.pinned, count, rows, by);
            return true;
        }
        let Some(index) = index.filter(|_| inside) else {
            return true;
        };
        crate::menu::pin(list.selected, &mut list.pinned, count, rows, 0);
        list.selected = index;
        if matches!(mouse.kind, MouseEventKind::Down(_))
            && let Some(choice) = list.picked().cloned()
        {
            self.choose_model(&choice, true);
        }
        true
    }

    /// 默认的聊天模型写不进配置（`config.set` 被拒）：会话已经换过去了，只说默认没存上（2026-12-05 照 LiteMiyu）。
    pub(super) fn default_unsaved(&mut self, message: &str) {
        let reason = message.trim_end().trim_end_matches(['。', '.']);
        let note = self
            .config
            .text
            .model_panel
            .default_unsaved
            .replace("{reason}", reason);
        self.hint(note, false);
    }

    fn close_models(&mut self) {
        self.boxes.panel = None;
        self.boxes.model_list = None;
    }

    /// 换成选中的那个：没有 key 的不换，提示为什么；别的（冷却着的也是，[`crate::core::ChoiceState::pickable`]）交给核心，关框。
    /// `default` 的同时写成新会话的默认（`Enter`、点一下、`/model 名字`），不是的只换这个会话（`Ctrl+S`、`s`）。
    fn choose_model(&mut self, choice: &Choice, default: bool) {
        if !choice.state.pickable() {
            let note = self.config.text.model_panel.refuse_no_key.clone();
            self.hint(note, false);
            return;
        }
        self.close_models();
        // 不弹提示：底栏当场就写成选的那个（2026-10-01 项目主人：改模型、思考强度不要通知）。核心答应了再照新的
        // 模型刷新思考强度（`updates.rs`）。这个会话已经在用的不再换。
        if self.talk.transcript.model_ref() != Some(choice.reference.as_str()) {
            self.link
                .core
                .send(Command::Configure(choice.reference.clone()));
        }
        // 手动换的也记成新会话的默认（2026-10-02 项目主人定；2026-12-05 照 LiteMiyu：`Enter` 设默认）：选的就是正在用的、
        // 默认不是它的也写。写不进的弹「已切换，但默认没有保存」（`updates.rs`）。
        if default && self.link.default_chat.as_deref() != Some(choice.reference.as_str()) {
            self.link
                .core
                .send(Command::SetChat(choice.reference.clone()));
        }
    }
}
