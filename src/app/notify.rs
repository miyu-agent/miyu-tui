//! 界面这一边什么时候通知（蓝图 `tui.md`「系统通知」第 1、6 条）：一轮结束弹「回答好了」「出错了」，抽屉打开弹
//! 「在等你确认」「在等你回答」；另报状态（在做、在等、出错、空闲）。弹不弹、响不响由 `notify::plan` 定。

use super::App;
use crate::core::{EndReason, Push, Update};
use crate::notify::{Event, State, Wait, Who};

impl App {
    /// 核心的一条消息过一遍通知，在正文收它之前：没有在跑的一轮的结束不弹（核心重启以后补推的），手动压缩、清空那一轮
    /// 不弹。
    pub(super) fn notify_core(&mut self, update: &Update) {
        // 补发来的是以前的事：不弹、不响（「会话列表」第 6 条）。
        if self.talk.transcript.replaying() {
            return;
        }
        let seen = self.talk.transcript.running.is_some();
        let manual = self.talk.transcript.manual_turn();
        self.introduce();
        // 看着的是列进来的场所会话（核心 VL-1）：人在这边答不了，语音那边每说一轮都弹太吵，不弹。
        if let Update::Push(Push::TurnEnded(reason)) = update
            && seen
            && !manual
            && !self.talk.viewing_listed()
        {
            match reason {
                EndReason::Completed => self.notifier.tell(Event::Replied),
                EndReason::Error => self.notifier.tell(Event::Failed),
                EndReason::Interrupted | EndReason::Other(_) => {}
            }
        }
    }

    /// 抽屉开了一个（新开的、了结一个轮到下一个的）：弹「在等你确认」「在等你回答」。
    pub(super) fn notify_drawer(&mut self) {
        let Some(waiting) = self.waiting() else {
            return;
        };
        self.introduce();
        let event = match waiting {
            Wait::Answer => Event::Asking,
            Wait::Approval => Event::Approving,
        };
        // 列进来的场所会话（核心 VL-1）问的：人在这边答不了，不弹。
        if !self.talk.viewing_listed() {
            self.notifier.tell(event);
        }
    }

    /// 照主会话现在的样子报状态，一样的不再报：核心的一条消息办完以后、每一帧都看一眼，不用各处自己记着报。看着子代理的会话时
    /// 照停放着的主会话报（子代理一轮做完不是这里做完了，2027-01-01 审查查出）。正在补发的先不报：那是以前的事，补完再看。
    pub fn settle_state(&mut self) {
        let home = self.talk.home.as_ref();
        let parked = home.and_then(|main| self.talk.parked.get(main));
        let main = parked.map_or(&self.talk.transcript, |parked| &parked.transcript);
        if !main.replaying() {
            let (running, failed) = (main.running.is_some(), main.failed);
            self.notifier
                .state(state_of(self.waiting(), running, failed));
        }
    }

    /// 开着的抽屉在等你做什么；没有开着的是 `None`。
    fn waiting(&self) -> Option<Wait> {
        let drawer = self.talk.drawers.current.as_ref()?;
        Some(if drawer.is_question() {
            Wait::Answer
        } else {
            Wait::Approval
        })
    }
}

impl App {
    /// 接下来的通知是这个会话的（「系统通知」第 3 条）：标题写会话的人格的名字、图标用它的头像（2026-11-10 项目主人；存下来了的，
    /// 终端显示不了图也照样用），会话标题接在正文前面；无人格的标题写程序名。
    fn introduce(&mut self) {
        let title = self.talk.transcript.title.clone();
        let who = self.who(self.talk.transcript.persona.as_deref());
        self.notifier.about(title, who);
    }

    /// 人格 `persona` 在通知上的样子：名字（照列表，没有的写编号）、存下来的头像文件。无人格（空着、编号空）的是 `None`。
    pub(super) fn who(&self, persona: Option<&str>) -> Option<Who> {
        let id = persona.filter(|id| !id.is_empty())?;
        let row = self.talk.persona.list.iter().flatten().find(|p| p.id == id);
        let avatar = row
            .and_then(|p| p.avatar.as_deref())
            .and_then(|version| self.media.avatars.file(version));
        Some(Who {
            name: self.talk.persona.name(id).to_string(),
            avatar,
        })
    }

    /// 会话列表里这个会话的人格（没见过、无人格的是 `None`）。
    pub(super) fn session_persona(&self, session: &str) -> Option<String> {
        self.talk
            .sessions_seen
            .iter()
            .flatten()
            .find(|s| s.session == session)?
            .persona
            .clone()
    }
}

/// 报哪种状态（蓝图「系统通知」第 6、10 条）：有抽屉开着就是在等，在等你比在做要紧；不然一轮在跑是在做；都没有的，上一轮
/// 出错停下了是出错，不然空闲。
fn state_of(waiting: Option<Wait>, running: bool, failed: bool) -> State {
    match waiting {
        Some(wait) => State::Blocked(wait),
        None if running => State::Working,
        None if failed => State::Failed,
        None => State::Idle,
    }
}

#[cfg(test)]
mod tests {
    use super::state_of;
    use crate::notify::{State, Wait};

    #[test]
    fn an_open_drawer_outranks_a_running_turn() {
        // 2026-10-01 查出来：别处来的话在抽屉开着时开了一轮，原来报成在做，一轮结束才改回在等。
        for wait in [Wait::Approval, Wait::Answer] {
            assert_eq!(state_of(Some(wait), true, false), State::Blocked(wait));
            assert_eq!(state_of(Some(wait), false, true), State::Blocked(wait));
        }
        assert_eq!(state_of(None, true, true), State::Working);
        assert_eq!(state_of(None, false, true), State::Failed);
        assert_eq!(state_of(None, false, false), State::Idle);
    }
}
