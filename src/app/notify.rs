//! 界面这一边什么时候通知（蓝图 `tui.md`「系统通知」第 1、6 条）：一轮结束弹「回答好了」「出错了」，抽屉打开弹
//! 「在等你确认」「在等你回答」；在 herdr 里报在做、在等、空闲。弹不弹、响不响由 `notify::plan` 定。

use super::App;
use crate::core::{EndReason, Push, Update};
use crate::notify::{Event, State, Who};

impl App {
    /// 核心的一条消息过一遍通知，在正文收它之前：没有在跑的一轮的结束不弹（核心重启以后补推的），手动压缩、清空那一轮
    /// 不弹。
    pub(super) fn notify_core(&mut self, update: &Update) {
        // 补发来的是以前的事：不弹、不响、不报；补完了照这时在不在跑报一次 herdr（「会话列表」第 6 条）。
        if self.talk.transcript.replaying() {
            if let Update::Push(Push::Clock(None)) = update {
                let running = self.talk.transcript.running.is_some();
                self.notifier
                    .state(herdr_state(self.talk.drawers.open(), running));
            }
            return;
        }
        let seen = self.talk.transcript.running.is_some();
        let manual = self.talk.transcript.manual_turn();
        self.introduce();
        match update {
            // 一轮开始：有抽屉开着的照旧在等（别处来的话可以在抽屉开着时开一轮）。
            Update::Push(Push::TurnStarted(..)) => {
                self.notifier
                    .state(herdr_state(self.talk.drawers.open(), true));
            }
            Update::Push(Push::TurnEnded(reason)) => {
                // 看着的是列进来的场所会话（核心 VL-1）：人在这边答不了，语音那边每说一轮都弹太吵，不弹。
                if seen && !manual && !self.talk.viewing_listed() {
                    match reason {
                        EndReason::Completed => self.notifier.tell(Event::Replied),
                        EndReason::Error => self.notifier.tell(Event::Failed),
                        EndReason::Interrupted | EndReason::Other(_) => {}
                    }
                }
                // 一轮结束：还有开着的抽屉的在等，不然空闲。
                self.notifier
                    .state(herdr_state(self.talk.drawers.open(), false));
            }
            Update::Disconnected => {
                self.notifier.state(State::Idle);
            }
            _ => {}
        }
    }

    /// 抽屉开了一个（新开的、了结一个轮到下一个的）：弹「在等你确认」「在等你回答」，报在等。
    pub(super) fn notify_drawer(&mut self) {
        if self.talk.drawers.current.is_none() {
            return;
        }
        self.introduce();
        let Some(drawer) = self.talk.drawers.current.as_ref() else {
            return;
        };
        let event = if drawer.is_question() {
            Event::Asking
        } else {
            Event::Approving
        };
        // 列进来的场所会话（核心 VL-1）问的：人在这边答不了，不弹。
        if !self.talk.viewing_listed() {
            self.notifier.tell(event);
        }
        self.notifier.state(State::Blocked);
    }

    /// 没有在等你的了：一轮还在跑的在做，不然空闲；还有开着的抽屉的在等。
    pub(super) fn settle_state(&mut self) {
        let state = herdr_state(
            self.talk.drawers.open(),
            self.talk.transcript.running.is_some(),
        );
        self.notifier.state(state);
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

/// 在 herdr 里报哪种（蓝图「系统通知」第 6 条）：有抽屉开着就是在等，在等你比在做要紧；不然一轮在跑是在做，都没有是空闲。
fn herdr_state(drawer_open: bool, running: bool) -> State {
    if drawer_open {
        State::Blocked
    } else if running {
        State::Working
    } else {
        State::Idle
    }
}

#[cfg(test)]
mod tests {
    use super::herdr_state;
    use crate::notify::State;

    #[test]
    fn an_open_drawer_outranks_a_running_turn() {
        // 2026-10-01 查出来：别处来的话在抽屉开着时开了一轮，原来报成在做，一轮结束才改回在等。
        assert_eq!(herdr_state(true, true), State::Blocked);
        assert_eq!(herdr_state(true, false), State::Blocked);
        assert_eq!(herdr_state(false, true), State::Working);
        assert_eq!(herdr_state(false, false), State::Idle);
    }
}
