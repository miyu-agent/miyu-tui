//! `/sessions`：会话列表的框和切会话（蓝图 `tui.md`「会话列表 `/sessions`」）。打字筛（按键模式是 Vim 时先按 `/`），`↑` `↓` 选，`Enter` 切过去，
//! `Ctrl+P` 置顶、取消，`Ctrl+D` 按两次删，`Esc` 关；鼠标悬停选中、点一下切过去。
//!
//! 切走时原来那个还忙着的（有一轮在跑、有任务没报完）停放着、接着订阅，空下来再退订（第 4 条，和 `/new` 一个规矩）；
//! 切过去的停放着的直接换回来，没有的开一份空的正文，等核心补发以前的事件（第 5 条）。

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseEvent, MouseEventKind};
use ratatui::layout::Position;

use super::sessions::Parked;
use super::{App, Panel};
use crate::core::{Command, SessionInfo};
use crate::list_search::{self, Step};
use crate::session_list::SessionList;
use crate::transcript::Transcript;

impl App {
    /// 开框，向核心要列表；`word` 是 `/sessions 名字` 带的那个词（认得出唯一一个就直接切，不然填进搜索框）。
    pub(super) fn open_sessions(&mut self, word: Option<&str>) {
        if !self.reachable() {
            return;
        }
        let want = word
            .map(str::trim)
            .filter(|w| !w.is_empty())
            .map(str::to_string);
        // 这次启动里开过的：先照上次交回的画，交回新的再换（第 2 条：核心每列一次都把日志整份读一遍，会话多了慢）。
        let mut list = SessionList {
            current: self.talk.transcript.session.clone(),
            groups: self.talk.listed_groups.clone(),
            ..SessionList::default()
        };
        if let Some(seen) = self.talk.sessions_seen.clone() {
            list.replace(seen);
        }
        // 订着会话列表（核心 9-5）的，手上这一份一直是新的，不用再要；还没有的（老核心）照旧要一次。
        let fresh = self.talk.sessions_seen.is_some();
        if fresh && let Some(want) = want {
            if let Some(found) = list.only(&want) {
                let id = found.session.clone();
                if self.talk.transcript.session.as_deref() != Some(id.as_str()) {
                    self.switch_session(id);
                }
                return;
            }
            list.typed(want);
        } else {
            list.want = want;
        }
        self.boxes.session_list = Some(list);
        self.boxes.panel = Some(Panel::Sessions);
        if !fresh {
            self.link.core.send(Command::ListSessions);
        }
    }

    /// 会话列表推来一条变化（核心 9-5）。
    pub(super) fn session_changed(&mut self, change: crate::core::SessionChange) {
        // 删着的：「删掉了」来了才算完，这之前推来的整项不要（`core/sessions.rs` 的 `Deleting`）。
        if !self.talk.deleting.admits(&change) {
            return;
        }
        self.note_finished(&change);
        let Some(seen) = self.talk.sessions_seen.as_mut() else {
            return;
        };
        crate::core::apply_session_change(seen, change);
        // 照人最后一次发话重排（2026-11-16 项目主人，`core/spoken.rs`）：人发了话的挪到顶上，切进去、没人说话的轮不挪。
        crate::core::sort_sessions(seen);
        if let Some(list) = &mut self.boxes.session_list {
            list.replace(seen.clone());
        }
        self.note_last();
        self.titles_from_list();
        self.repoint_pick();
    }

    /// 点了侧边栏「最近会话」的第 `row` 行（不算标题）：切过去；当前这个不动（「后台命令、子代理和侧边栏」第 7 条）。
    pub(super) fn recent_clicked(&mut self, row: u16) {
        let Some(session) = self.screen.recent.get(usize::from(row)).cloned() else {
            return;
        };
        if self.talk.transcript.session.as_deref() != Some(session.as_str()) {
            self.switch_session(session);
        }
    }

    /// 核心交回了列表。
    pub(super) fn sessions_listed(&mut self, mut all: Vec<SessionInfo>) {
        // 核心照最近动静交回：照人最后一次发话重排，重连、置顶以后整份重读也不跳（`core/spoken.rs`）。
        crate::core::sort_sessions(&mut all);
        self.talk.sessions_seen = Some(all.clone());
        self.note_last();
        if let Some(list) = &mut self.boxes.session_list {
            list.replace(all);
            if let Some(want) = list.want.take() {
                match list.only(&want).map(|s| s.session.clone()) {
                    Some(id) => {
                        self.close_sessions();
                        if self.talk.transcript.session.as_deref() != Some(id.as_str()) {
                            self.switch_session(id);
                        }
                    }
                    None => list.typed(want),
                }
            }
        }
        self.titles_from_list();
        self.repoint_pick();
    }

    /// 按页读的会话，起标题、改名的事件可能在更早的页里：正文里还没有标题的照会话列表补上（「会话列表」第 5 条「按页
    /// 读」）。读最新一页那一刻会话列表可能还没到，到了再补。
    fn titles_from_list(&mut self) {
        let Some(seen) = &self.talk.sessions_seen else {
            return;
        };
        let transcripts = std::iter::once(&mut self.talk.transcript)
            .chain(self.talk.parked.values_mut().map(|p| &mut p.transcript));
        for transcript in transcripts.filter(|t| t.title.is_none()) {
            let listed = transcript
                .session
                .as_deref()
                .and_then(|id| seen.iter().find(|s| s.session == id))
                .and_then(|s| Some((s.title.clone()?, s.named)));
            if let Some((title, named)) = listed {
                transcript.title = Some(title);
                transcript.named = named;
            }
        }
    }

    /// 框开着时的按键。
    pub(super) fn sessions_key(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let vim = self.config.layout.vim;
        let Some(list) = self.boxes.session_list.as_mut() else {
            self.boxes.panel = None;
            return;
        };
        // 空格勾选；按键模式是 Vim 时按了 `/` 打字时空格是字（拆段搜）。
        let ticking = key.code == KeyCode::Char(' ') && !list.typing;
        if !ctrl && !ticking {
            match list_search::key(vim, &mut list.typing, &list.query, key) {
                Step::Query(query) => return list.typed(query),
                Step::Kept => return,
                Step::Pass => {}
            }
        }
        match key.code {
            KeyCode::Esc => self.close_sessions(),
            KeyCode::Up => list.step(false),
            KeyCode::Down => list.step(true),
            KeyCode::Enter => {
                if let Some(id) = list.picked().map(|s| s.session.clone()) {
                    self.switch_session(id);
                }
            }
            KeyCode::Char(' ') => {
                if let Some(list) = self.boxes.session_list.as_mut() {
                    list.tick();
                }
            }
            KeyCode::Char('a') if ctrl => {
                if let Some(list) = self.boxes.session_list.as_mut() {
                    list.tick_all();
                }
            }
            KeyCode::Char('p') if ctrl => self.toggle_pin(),
            KeyCode::Char('d') if ctrl => self.delete_picked(),
            _ => {}
        }
    }

    /// 鼠标在框上：悬停选中，点一下切过去；交回归不归它。
    pub(super) fn sessions_mouse(&mut self, mouse: MouseEvent, at: Position) -> bool {
        if self.boxes.panel != Some(Panel::Sessions) {
            return false;
        }
        let areas = self.screen.areas;
        if !areas.menu.contains(at) {
            return false;
        }
        // 滚轮挪露出的那一段，选中的不动（照输入历史列表）。
        let by = match mouse.kind {
            MouseEventKind::ScrollUp => -1,
            MouseEventKind::ScrollDown => 1,
            _ => 0,
        };
        if by != 0 {
            let rows = self.config.layout.session_rows.max(1);
            if let Some(list) = self.boxes.session_list.as_mut() {
                let count = list.matches().len();
                crate::menu::pin(list.selected, &mut list.pinned, count, rows, by);
            }
            return true;
        }
        let row = at.y.checked_sub(areas.menu_text.y).map(usize::from);
        let index = row.and_then(|row| self.screen.panel_rows.get(row).copied().flatten());
        let Some(index) = index.filter(|_| areas.menu_text.contains(at)) else {
            return true;
        };
        let Some(list) = self.boxes.session_list.as_mut() else {
            return true;
        };
        let rows = self.config.layout.session_rows.max(1);
        let count = list.matches().len();
        crate::menu::pin(list.selected, &mut list.pinned, count, rows, 0);
        list.selected = index;
        list.armed = None;
        if matches!(mouse.kind, MouseEventKind::Down(_))
            && let Some(id) = list.picked().map(|s| s.session.clone())
        {
            self.switch_session(id);
        }
        true
    }

    fn close_sessions(&mut self) {
        self.boxes.panel = None;
        // 框里改过的（置顶、删了的）记下来，下次开框先照它画。
        if let Some(list) = self.boxes.session_list.take().filter(|l| l.loaded) {
            self.talk.sessions_seen = Some(list.all);
        }
    }

    /// 置顶、取消选中的那个：框里当场换，再向核心要一份新的。
    fn toggle_pin(&mut self) {
        let list = self.boxes.session_list.as_ref();
        let Some(session) = list
            .and_then(SessionList::picked)
            .map(|s| s.session.clone())
        else {
            return;
        };
        // 列进来的场所会话只能看（核心 VL-1）：不发。
        if self.refuse_view_only(Some(session.clone())) {
            return;
        }
        let Some(list) = self.boxes.session_list.as_mut() else {
            return;
        };
        let mut all = std::mem::take(&mut list.all);
        let mut pinned = false;
        for info in all.iter_mut().filter(|s| s.session == session) {
            info.pinned = !info.pinned;
            pinned = info.pinned;
        }
        list.replace(all);
        // 框里当场改，不向核心重读整份列表（慢，读回来还会跳，第 2 条）。
        self.link.core.send(Command::Pin { session, pinned });
        let texts = &self.config.text.sessions;
        let note = if pinned {
            &texts.pinned
        } else {
            &texts.unpinned
        };
        self.hint(note.clone(), false);
    }

    /// `Ctrl+D`：删勾了的全部、没勾的删选中的那一个；整批按第一次提示再按一次，第二次才删（第 2 条）。正在用的也能删
    /// （2026-11-02 项目主人）：先切到剩下的里最近有动静的那个，一个都不剩的开新会话，再删；它有一轮在跑的先打断。
    fn delete_picked(&mut self) {
        let main = self.talk.main_session();
        let running = self.talk.transcript.running.is_some();
        let texts = self.config.text.sessions.clone();
        let untitled = self.config.text.untitled.clone();
        let Some(list) = self.boxes.session_list.as_mut() else {
            return;
        };
        let doomed = list.doomed();
        let mine = main.as_ref().is_some_and(|m| doomed.contains(m));
        if mine && running {
            self.hint(texts.delete_running, false);
            return;
        }
        let title = |list: &SessionList, id: &str| {
            let found = list.all.iter().find(|s| s.session == id);
            found
                .and_then(|s| s.title.clone())
                .unwrap_or(untitled.clone())
        };
        let note = match doomed.as_slice() {
            // 选中的是列进来的场所会话（核心 VL-1，`doomed` 不带它）：说一声只能看。
            [] => {
                let picked = list.picked().map(|s| s.session.clone());
                self.refuse_view_only(picked);
                return;
            }
            [one] => title(list, one),
            many => many.len().to_string(),
        };
        let one = doomed.len() == 1;
        if list.armed.as_ref() != Some(&doomed) {
            list.armed = Some(doomed);
            let ask = if one {
                texts.delete_again.replace("{title}", &note)
            } else {
                texts.delete_many.replace("{count}", &note)
            };
            self.hint(ask, false);
            return;
        }
        let next = list.next_after(&doomed);
        list.remove(&doomed);
        // 删的里有正在用的：先切走（切到最近的那个，都删光了开新会话），旧的照切走的规矩退订，再删。
        if mine {
            match next {
                Some(next) => self.switch_session(next),
                None => self.new_session(),
            }
        }
        // 手上那一份会话列表也当场拿掉，记着删着的（`core/sessions.rs` 的 `Deleting`）。
        self.talk
            .deleting
            .start(self.talk.sessions_seen.as_mut(), &doomed);
        for session in doomed {
            self.typing.drafts.remove(&session);
            // 切走时还忙着、停放着的：不再订阅。
            if let Some(parked) = self.talk.parked.remove(&session) {
                self.talk.left.retain(|s| *s != session);
                self.drop_children(&parked.board);
                self.link.core.send(Command::Unwatch(session.clone()));
            }
            self.link.core.send(Command::Delete(session));
        }
        let done = if one {
            texts.deleted.replace("{title}", &note)
        } else {
            texts.deleted_many.replace("{count}", &note)
        };
        // 照普通通知的颜色，不用绿色（发版前 check 12、32，2026-11-09、11-10 项目主人：通知的框不该是绿色）。
        self.hint(done, false);
    }

    /// 切到 `session`（第 4、5 条）：停放着的（切走时还忙着的）直接换上来；别的先开一份停放着的空正文收补发来的，
    /// 补完了再换上来，这之间照旧显示原来那个（不闪空会话的首页）。
    pub(super) fn switch_session(&mut self, session: String) {
        self.talk.unseen.remove(&session);
        self.close_sessions();
        self.leave_child();
        if self.talk.transcript.session.as_deref() == Some(session.as_str()) {
            return;
        }
        // 正在补发的就是它（点了以后还没换上来又点一下）：等补完换上来，不把停放着的空正文提前换上（2026-10-27 项目主人报：
        // 侧边栏切会话有时一闪空会话的画面；伪终端连点两下复现）。
        if self.talk.opening(&session) {
            return;
        }
        let keep = self.talk.busy_here();
        self.link.core.send(Command::Open {
            session: session.clone(),
            keep,
        });
        if !self.talk.parked.contains_key(&session) {
            // 从头重读：以前记下的它的提问忘掉（搁着的也不要了），补发来的照新的认。
            self.talk.asks.forget(&session);
            self.talk.drawers.drop_held(&session);
            let mut fresh = Transcript::default();
            fresh.opening(session.clone());
            fresh.link = self.talk.transcript.link.clone();
            fresh.level = self.talk.transcript.level;
            let parked = Parked {
                transcript: fresh,
                ..Parked::default()
            };
            self.talk.parked.insert(session.clone(), parked);
            self.talk.opening = Some((session, keep));
            return;
        }
        self.swap_in(&session, keep);
    }

    /// 补发完了（或者补不成）：把在补发的那个换上来。
    pub(super) fn opened(&mut self) {
        if let Some((session, keep)) = self.talk.opening.take() {
            self.swap_in(&session, keep);
        }
    }

    /// 换上停放着的 `session`，原来那个照 `keep` 停放或者不要了。输入框里那个会话的一份留给原来那个会话，换上来的放回它
    /// 自己的（没有的空着；发版前 check 第 17 条，`desks.rs`）。
    fn swap_in(&mut self, session: &str, keep: bool) {
        self.swap_desk(Some(session));
        self.park_current(keep);
        if let Some(back) = self.talk.parked.remove(session) {
            self.talk.left.retain(|s| s != session);
            let link = self.talk.transcript.link.clone();
            self.talk.transcript = back.transcript;
            self.talk.transcript.link = link;
            self.talk.board = back.board;
            self.screen.view = back.view;
            // 停放着的时候时间线收起、正文变短了：切走那一刻「只往下走」记下的底边作废，不然只露最底下一行、上面一片空白
            // （2026-11-16 项目主人报）。滚上去看着的地方照旧留着。
            self.screen.view.settle();
            // 补完换上来的这一下当场画，不等下一拍（「每一帧」；2026-10-15 查出 `--resume` 打开长会话时正文要等到上一帧
            // 后面的那一拍，白等二十多毫秒）。
            self.screen.draw_now = true;
        }
        self.prune();
        // 换了会话树：这棵树里搁着的提问放回来弹，原来那棵的搁起来（「确认和提问的抽屉」第 10 条）。
        let family = self.talk.family();
        let was_open = self.talk.drawers.open();
        self.talk
            .drawers
            .regroup(&|owner: &str| family.iter().any(|f| f == owner));
        if !was_open && self.talk.drawers.open() {
            self.notify_drawer();
        }
    }
}
