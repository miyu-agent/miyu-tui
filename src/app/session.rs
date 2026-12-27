//! 和核心的会话打交道的几样：连不上时发不出去（蓝图 `tui.md`「连核心」第 8 条）、`/new` 开新会话、刚开还没说话时
//! 撤销、压缩、清空当场答（「斜杠命令」`/new`），切权限级别（「权限级别」第 2 条）。

use super::App;
use crate::commands::Run;
use crate::core::{Command, Update};
use crate::transcript::Link;

impl App {
    /// 发给核心的发不发得出去：连不上时（左下角是红字）不发，弹提示；正在连、正在重连的排着，连上再发。
    pub(super) fn reachable(&mut self) -> bool {
        // 正在停核心、停好了就退出（`shutdown.rs`）：不再发，字留着。
        if self.talk.transcript.link == Link::Stopping {
            return false;
        }
        // 核心是人停的：人敲了话、点了命令就是要用，拉起来，这一句排着、连上再发（核心 CS-5 的「人要用」）。
        if matches!(self.talk.transcript.link, Link::Stopped(_)) {
            self.start_core();
            return !self.switching();
        }
        if matches!(self.talk.transcript.link, Link::Down(_)) {
            let note = self.config.text.not_connected.clone();
            self.hint(note, false);
            return false;
        }
        !self.switching()
    }

    /// 切会话还没换上来（新会话的历史还在读，通常不到一秒）：命令已经对着新会话，看着的还是原来那个，对着会话的命令
    /// 这一下不做，字留在输入框，弹「正在切换会话」（review B1，2026-10-11：原来回车的话画进原来那个、发给了新的）。
    /// 交回是不是在切。
    pub(super) fn switching(&mut self) -> bool {
        if self.talk.opening.is_none() {
            return false;
        }
        let note = self.config.text.switching.clone();
        self.hint(note, false);
        true
    }

    /// `/new`：清界面回首页，第一句话时再开。旧会话在跑的那一轮照跑完；它还有后台任务在跑的，照样订阅着、停放起来，
    /// 任务都报完了再退订（「后台命令、子代理和侧边栏」）；没有的马上退订，连它的子代理一起。
    pub(super) fn new_session(&mut self) {
        self.new_session_preset(None);
    }

    /// `/new [预设]`：同 [`Self::new_session`]，若提前指定了预设则直接用于该新会话，不重复发默认预设。
    pub(super) fn new_session_preset(&mut self, preset: Option<String>) {
        self.leave_child();
        let (keep, park) = self.stop_opening();
        // 底栏先照旧写原来的模型、思考强度，等核心交回默认的再换（2026-10-02 项目主人报：开新会话底栏闪一下；手动
        // 换的就是新会话的默认，多半一样）。
        let shown = self.talk.transcript.footer_model();
        self.link.core.send(Command::New { keep });
        self.swap_desk(None);
        self.park_current(park);
        self.prune();
        self.talk.transcript.keep_footer_model(shown);
        // 空会话的底栏照默认的聊天模型写（`effort.rs`）。
        self.refresh_effort();
        // 新会话直接用默认人格、预设（或指定预设），再读一次列表。
        self.forget_picks_with(preset);
        // 工作区回到终端所在的目录（第 4 条）。
        self.forget_workspace();
    }

    /// `/new` 时还在切过去（要切的会话还没读完）：不切了，交回给核心的 `keep` 和原来看着的那个停不停放（2026-11-28 审计
    /// 第 2 条：原来照旧切的样子办，核心那头对着的已经是要切的那个，`/new` 把它退订，补完的那一下不会来，`opening` 一直
    /// 留着，界面一直「正在切换会话」）。核心那头对着的是要切的那个、还没换上来：不留着订阅它，停放着等补发的空正文也不要；
    /// 原来看着的那个照切走那一刻说的办（核心那头那时已经照它留着或者退订了），空下来了的随后照常退订。没在切的照正在看的忙不忙。
    fn stop_opening(&mut self) -> (bool, bool) {
        let Some((opening, keep)) = self.talk.opening.take() else {
            let keep = self.talk.busy_here();
            return (keep, keep);
        };
        self.talk.asks.forget(&opening);
        if let Some(parked) = self.talk.parked.remove(&opening) {
            self.drop_children(&parked.board);
        }
        (false, keep)
    }

    /// `/delete`（发版前 check 12，2026-11-09 项目主人：「直接删除当前会话并去到新建会话的页面」）：不再问一次；
    /// 回答进行中的先打断再删（同会话列表里删正在用的）。先照 `/new` 回首页，旧的照切走的规矩退订，再删。
    pub(super) fn delete_current(&mut self) {
        let Some(session) = self.talk.main_session() else {
            return;
        };
        // 列进来的场所会话只能看（核心 VL-1）：不回首页、不发。
        if self.refuse_view_only(Some(session.clone())) {
            return;
        }
        if self.talk.transcript.running.is_some() {
            let note = self.config.text.sessions.delete_running.clone();
            self.hint(note, false);
            return;
        }
        let title = match &self.talk.home {
            None => self.talk.transcript.title.clone(),
            Some(_) => self.talk.sessions_seen.as_ref().and_then(|seen| {
                let found = seen.iter().find(|s| s.session == session);
                found.and_then(|s| s.title.clone())
            }),
        };
        let title = title.unwrap_or_else(|| self.config.text.untitled.clone());
        self.new_session();
        let doomed = [session];
        self.talk
            .deleting
            .start(self.talk.sessions_seen.as_mut(), &doomed);
        let [session] = doomed;
        self.typing.drafts.remove(&session);
        // 还有后台任务、停放着的：不再订阅。
        if let Some(parked) = self.talk.parked.remove(&session) {
            self.talk.left.retain(|s| *s != session);
            self.drop_children(&parked.board);
            self.link.core.send(Command::Unwatch(session.clone()));
        }
        self.link.core.send(Command::Delete(session));
        let done = self.config.text.sessions.deleted.replace("{title}", &title);
        // 普通通知的颜色，不用绿色（同一天验收时项目主人）。
        self.hint(done, false);
    }

    /// 主会话不存在了（在别处删了、`--resume` 的编号不对；review B3，2026-10-11 项目主人定）：切过去的就是它的先换上来，
    /// 看着子会话的回主会话；正文末尾红字写「会话不存在」，上面的留着看，下一句话像按过 `/new` 一样开新会话。
    pub(super) fn session_gone(&mut self, session: &str) {
        if self.talk.opening(session) {
            self.opened();
        }
        self.leave_child();
        let hints = &self.config.text.refusal_hints;
        let text = hints.get("session_not_found").cloned().unwrap_or_default();
        self.talk.transcript.gone(text);
    }

    /// 会话不存在以后的第一句话：先换一份空的正文（像按过 `/new`，底栏照旧写原来的模型），再发；核心那头已经不对着它，
    /// 这一句开新会话。别的时候什么都不做。
    pub(super) fn leave_gone(&mut self) {
        if !self.talk.transcript.gone {
            return;
        }
        let shown = self.talk.transcript.footer_model();
        self.park_current(false);
        self.talk.transcript.keep_footer_model(shown);
    }

    /// 正在看的会话换下来：还忙着的（`keep`）停放着，等它空下来再退订；不然连它的子代理一起不要了。换上一份空的正文。
    pub(super) fn park_current(&mut self, keep: bool) {
        let old = self.talk.transcript.split_off();
        let board = std::mem::take(&mut self.talk.board);
        match old.session.clone() {
            Some(session) if keep => {
                self.talk.left.push(session.clone());
                let mut view = std::mem::take(&mut self.screen.view);
                view.park();
                let parked = super::sessions::Parked {
                    transcript: old,
                    board,
                    view,
                };
                self.talk.parked.insert(session, parked);
            }
            // 不要了：连它的子代理、记下的提问一起。
            _ => {
                if let Some(session) = &old.session {
                    self.talk.asks.forget(session);
                }
                self.drop_children(&board);
            }
        }
        self.screen.view = Default::default();
        self.boxes.panel = None;
        *self.media.row_cache.borrow_mut() = Default::default();
        self.media.md_cache.borrow_mut().clear();
        // 换上的是一份空的正文：新会话的首页照配置的开局级别画（切会话的随后整份换掉）。
        self.talk.level_picked = false;
        self.show_default_level();
    }

    /// Tab、Shift+Tab：切到下一档，告诉核心，等 `session.policy_changed` 来了再画（「权限级别」第 2 条）。会话还没开的
    /// 界面先照按的画，核心那边开会话时补发；连不上核心的发不出去。
    pub(super) fn cycle_level(&mut self) {
        if !self.reachable() {
            return;
        }
        let target = self
            .talk
            .transcript
            .next_level(&self.config.layout.level_cycle);
        // 还没开会话（连着、正在连都算）：照按的画，记着这一回按过，配置再读到也不盖。
        if self.talk.transcript.session.is_none() {
            self.talk.transcript.level = target;
            self.talk.level_picked = true;
        }
        self.link.core.send(Command::Level(target));
    }

    /// 还没开会话的首页照配置的开局级别画（2026-10-14 项目主人报：选了完全放开，首页、会话里都写工作区）；这一回按过
    /// Tab 的照按的。
    pub(super) fn show_default_level(&mut self) {
        if self.talk.transcript.session.is_none() && !self.talk.level_picked {
            self.talk.transcript.level = self.talk.default_level;
        }
    }

    /// 按过 `/new`、还没说话：连着核心，却还没开会话。
    pub(super) fn not_opened(&self) -> bool {
        self.talk.transcript.session.is_none() && self.talk.transcript.link == Link::Ready
    }

    /// 还没开的会话没有能撤销、恢复、压缩的：照核心会说的当场答，不去开一个会话。
    pub(super) fn nothing_yet(&mut self, run: Run) {
        let reason = match run {
            Run::Revert => "nothing_to_revert",
            Run::Unrevert => "nothing_to_unrevert",
            Run::Clear => "nothing_to_clear",
            Run::Stop => "nothing_to_stop",
            Run::Redo | Run::Edit => "not_redoable",
            Run::Recap => "nothing_to_recap",
            Run::Rename => "nothing_to_rename",
            Run::Delete => "nothing_to_delete",
            _ => "nothing_to_compact",
        };
        self.core(Update::Refused {
            reason: Some(reason.to_string()),
            message: String::new(),
        });
    }

    /// `/rename`：去掉前后空白交给核心改名，太长的当场提示不发；空的让模型照最近的对话重起一个（核心 TT-1，2026-11-11
    /// 项目主人：原来是去掉标题；蓝图「改名」第 1、2 条）；只写一个 `-` 的去掉标题（2026-11-12 项目主人：去掉标题另留一个入口）。
    pub(super) fn rename(&mut self, words: Option<&str>) {
        // 列进来的场所会话只能看（核心 VL-1）：改名、重起都不发。
        if self.refuse_view_only(self.talk.transcript.session.clone()) {
            return;
        }
        let Some(title) = words.map(str::trim).filter(|w| !w.is_empty()) else {
            self.link.core.send(Command::Retitle);
            return;
        };
        if title == "-" {
            self.link.core.send(Command::Rename(None));
            return;
        }
        let max = self.config.layout.title_max;
        if title.chars().count() > max {
            let note = self
                .config
                .text
                .rename
                .too_long
                .replace("{max}", &max.to_string());
            self.hint(note, false);
            return;
        }
        self.link
            .core
            .send(Command::Rename(Some(title.to_string())));
    }
}
