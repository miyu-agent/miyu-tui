//! `/effort`：换这个会话的思考强度（蓝图 `tui.md`「配置与模型」思考强度，核心 SM-1）。开框时向核心要一次 `model.list`，
//! 照正在请求的模型（没有的照会话的引用、默认的聊天模型）列它的几级，第一行「跟随设置」；`Enter`（和鼠标点选）换当前会话
//! 并写成这个模型的默认（`s`、`Ctrl+S` 只换当前会话；第 0 行「跟随设置」只清会话覆盖、不动默认），关框，不弹提示，成了底栏
//! 当场变。还没开会话的记着，开会话时带上。用的是模型池的提示一句，不开框（2026-10-02、10-30 项目主人定：池不能设）；开框
//! 以前就看（2026-10-30 项目主人报：先闪一下大框才关）。`/effort 档位` 带参数直接换（同 `Enter`）、不开框，对不上的照常开框。

use ratatui::crossterm::event::{KeyCode, KeyEvent, MouseEvent, MouseEventKind};
use ratatui::layout::Position;

use super::defaults::{ARGUMENT_SETS_DEFAULT, only_switch};
use super::{App, Panel};
use crate::core::{Command, EffortList, Efforts};

impl App {
    /// 开框，向核心要几级；`word` 是 `/effort 档位` 带的那个词（交回来以后照它直接换）。
    pub(super) fn open_effort(&mut self, word: Option<&str>) {
        if !self.reachable() {
            return;
        }
        // 会话的引用、没开会话时默认的聊天模型是池的：当场提示，不开框。还不知道的（刚连上）照旧开框等核心交回来再看。
        let reference = self
            .talk
            .transcript
            .model_ref()
            .or(self.link.default_chat.as_deref());
        if reference.is_some_and(|r| r.starts_with('@')) {
            let note = self.config.text.effort.need_model.clone();
            self.hint(note, false);
            return;
        }
        self.boxes.efforts = None;
        self.boxes.effort_default = None;
        self.boxes.effort_want = word
            .map(str::trim)
            .filter(|w| !w.is_empty())
            .map(str::to_string);
        self.boxes.panel = Some(Panel::Effort { selected: 0 });
        self.refresh_effort();
    }

    /// 向核心要一次 `model.list`，底栏照它写模型和这一档：连上核心（读到默认的聊天模型以后）、`/new` 以后、换了强度以后
    /// （2026-10-02 项目主人报：空会话的底栏没有模型、强度，换了强度要等下一轮才变）。只要正在用的、会话的、默认的那几个
    /// （核心 V-6 上的 `models`，2026-10-15 核心转来：整份 120 KB，只为底栏一个模型名）；有池的、还不知道的要整份。
    pub(super) fn refresh_effort(&mut self) {
        let in_use = self
            .talk
            .transcript
            .model
            .as_ref()
            .map(|(m, e)| format!("{e}/{m}"));
        let refs = [
            self.talk.transcript.model_ref(),
            in_use.as_deref(),
            self.link.default_chat.as_deref(),
        ];
        let wanted = crate::core::wanted_models(&refs);
        self.link.core.send(Command::ListEfforts(wanted));
    }

    /// 读到默认的聊天模型（`models.chat`，连上时和别的配置合成一条读）：记下，照它要底栏的模型资料；读不到的（核心不认、
    /// 没配）要整份。
    pub(super) fn chat_configured(&mut self, got: Option<&serde_json::Value>) {
        if let Some(chat) = got.and_then(|g| g["items"]["models.chat"]["value"].as_str()) {
            self.link.default_chat = Some(chat.to_string());
        }
        self.refresh_effort();
    }

    /// 核心交回了：底栏照它写；框开着的，找出改哪个模型、选着配置的默认那一级，用的是模型池的关框、提示一句。
    pub(super) fn efforts_listed(&mut self, list: EffortList) {
        // 收哪几种附件照同一份 `model.list`（`attachments.rs`）。
        self.link.abilities = list.abilities.clone();
        // 供应商的名字也照它（供应商侧工具那一步写是谁跑的，`ui/timeline/hosted.rs`）：变了的扔掉排好的行重排。
        if self.link.human.add_providers(&list.providers) {
            *self.media.row_cache.borrow_mut() = Default::default();
        }
        self.link.default_chat = list.chat.clone();
        self.footer_effort(&list);
        if !matches!(self.boxes.panel, Some(Panel::Effort { .. })) {
            return;
        }
        let Some(target) = self.effort_target(&list).cloned() else {
            self.boxes.panel = None;
            let note = self.config.text.effort.need_model.clone();
            self.hint(note, false);
            return;
        };
        // 框里标的「现在用的」是这个会话自己定的那一档，跟着配置的标第一行（不是配置的默认，核心 SM-1）。
        let mut target = target;
        self.boxes.effort_default = target.current.clone();
        target.current = self.talk.transcript.own_effort().map(str::to_string);
        let selected = crate::ui::effort_list::initial(&target);
        // `/effort 档位`：对上一级（或「跟随设置」）的直接换，不留框。
        let want = self.boxes.effort_want.take();
        let named = want.as_deref().and_then(|w| self.effort_row(&target, w));
        self.boxes.panel = Some(Panel::Effort { selected });
        self.boxes.efforts = Some(target);
        if let Some(index) = named {
            self.choose_effort(index, ARGUMENT_SETS_DEFAULT);
        }
    }

    /// 底栏：还没开会话的照默认的聊天模型写模型和这一档；开了的、改的就是正在用的那个，照新的最终值写这一档。会话自己定了
    /// 一档的照它，不拿配置的盖掉（核心 SM-1）。
    fn footer_effort(&mut self, list: &EffortList) {
        let Some(target) = self.effort_target(list).cloned() else {
            // 还没开会话、默认的是池（`@` 打头，没有思考强度可写）：底栏照写池（发版前 check 第 15 条，2026-11-09 项目主人报：
            // 原来这里就返回了，新会话页一直写着上一个会话带过来的模型）
            if self.talk.transcript.model_ref().is_none()
                && let Some(chat) = list.chat.as_deref().filter(|c| c.starts_with('@'))
            {
                self.talk.transcript.show_default(chat, None);
            }
            return;
        };
        if self.talk.transcript.model_ref().is_none() {
            self.talk
                .transcript
                .show_default(&target.reference, target.current.clone());
            return;
        }
        let in_use = self
            .talk
            .transcript
            .model
            .as_ref()
            .map(|(m, e)| format!("{e}/{m}"));
        if in_use.as_deref() == Some(target.reference.as_str())
            && self.talk.transcript.own_effort().is_none()
        {
            self.talk.transcript.set_effort(target.current);
        }
    }

    /// 改哪个模型：正在请求的那个，没有的照会话的引用，还没开会话的照默认的聊天模型。
    fn effort_target<'a>(&self, list: &'a EffortList) -> Option<&'a Efforts> {
        let in_use = self
            .talk
            .transcript
            .model
            .as_ref()
            .map(|(m, e)| format!("{e}/{m}"));
        list.target(in_use.as_deref(), self.talk.transcript.model_ref())
    }

    /// 框开着时的按键。
    pub(super) fn effort_key(&mut self, selected: usize, key: KeyEvent) {
        if only_switch(key, true) {
            self.choose_effort(selected, false);
            return;
        }
        let last = self.boxes.efforts.as_ref().map_or(0, |t| t.levels.len());
        let at = |selected| Some(Panel::Effort { selected });
        match key.code {
            KeyCode::Up => self.boxes.panel = at(selected.saturating_sub(1)),
            KeyCode::Down => self.boxes.panel = at((selected + 1).min(last)),
            KeyCode::Enter => self.choose_effort(selected, true),
            KeyCode::Esc => self.boxes.panel = None,
            _ => {}
        }
    }

    /// 鼠标在框上：悬停选中，点一下换；交回归不归它。
    pub(super) fn effort_mouse(&mut self, mouse: MouseEvent, at: Position) -> bool {
        let Some(Panel::Effort { .. }) = self.boxes.panel else {
            return false;
        };
        let areas = self.screen.areas;
        if !areas.menu.contains(at) {
            return false;
        }
        let row = at.y.checked_sub(areas.menu_text.y).map(usize::from);
        let index = row.and_then(|row| self.screen.panel_rows.get(row).copied().flatten());
        if let Some(index) = index.filter(|_| areas.menu_text.contains(at)) {
            self.boxes.panel = Some(Panel::Effort { selected: index });
            if matches!(mouse.kind, MouseEventKind::Down(_)) {
                self.choose_effort(index, true);
            }
        }
        true
    }

    /// `/effort 档位` 的那个词是第几行：跟这个模型的几级不分大小写整个对上的那一行，「跟随设置」（照界面的字）是第 0 行；
    /// 对不上的是 `None`。
    fn effort_row(&self, target: &Efforts, word: &str) -> Option<usize> {
        let word = word.trim().to_lowercase();
        if word == self.config.text.effort.default.to_lowercase() {
            return Some(0);
        }
        target
            .levels
            .iter()
            .position(|l| l.to_lowercase() == word)
            .map(|i| i + 1)
    }

    /// 换成第 `index` 行（第 0 行跟随设置）：交给核心，关框，不弹提示（2026-10-01 项目主人：改模型、思考强度不要通知）。
    /// `default` 是 `true`（`Enter`、点选、`/effort 档位`）且选了具体一档时，一并写成这个模型的默认；`s`/`Ctrl+S` 或第 0 行只切当前会话。
    fn choose_effort(&mut self, index: usize, default: bool) {
        self.boxes.panel = None;
        let Some(target) = self.boxes.efforts.take() else {
            return;
        };
        let level = index
            .checked_sub(1)
            .and_then(|i| target.levels.get(i).cloned());
        if index > 0 && level.is_none() {
            return;
        }
        if level != target.current {
            self.link.core.send(Command::SessionEffort(level.clone()));
        }
        let configured = self.boxes.effort_default.take();
        if default
            && let Some(level) = level
            && configured.as_deref() != Some(level.as_str())
        {
            self.link.core.send(Command::SetDefault {
                key: target.key,
                value: serde_json::Value::String(level),
            });
        }
    }

    /// 这个会话的思考强度换成了（核心答应了，或者还没开会话、当场算换成了）：定了一档的底栏当场写它；回到跟随设置的再要
    /// 一次 `model.list`，底栏照配置的那一档写（SM-1）。
    pub(super) fn effort_set(&mut self, level: Option<String>) {
        let back = level.is_none();
        self.talk.transcript.own_effort_set(level);
        if back {
            self.refresh_effort();
        }
    }
}
