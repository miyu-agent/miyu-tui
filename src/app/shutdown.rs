//! `/shutdown`：停止核心并退出（蓝图「停止核心并退出」）。停核心会断开网页界面，停下通讯平台的机器人、别处正在进行的回答，
//! 所以先问一次。点了「停止并退出」请核心停（`core.stop`），等它停好、断了线才退出：回到 shell 时核心已经不在了。

use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Position;

use super::{App, Panel};
use crate::core::{Command, Update};
use crate::oobe::asker::TAG_BASE;
use crate::transcript::Link;

/// `core.stop` 的请求编号。
const SHUTDOWN_TAG: u64 = TAG_BASE - 47;

/// 停止并退出。
const STOP: usize = 0;
/// 取消。
const CANCEL: usize = 1;

impl App {
    /// `/shutdown`：连着核心的开框问人，停在「取消」（会打断别处的，连着按两下回车不算点了头，同设置页删东西的框）；核心已经是停的，没有要停的，直接退出；没连上的停不了，弹一句。
    pub(super) fn ask_shutdown(&mut self) {
        if self.can_stop() {
            self.boxes.panel = Some(Panel::Shutdown { button: CANCEL });
        }
    }

    /// 这一刻停不停得了：核心已经是停的直接退出；没连上的弹「核心未连接」（不排着：晚些连上了才停，人早忘了）。
    fn can_stop(&mut self) -> bool {
        match self.talk.transcript.link {
            Link::Ready => return true,
            Link::Stopped(_) => self.quit = true,
            // 已经在停了：等着。
            Link::Stopping => {}
            _ => {
                let note = self.config.text.not_connected.clone();
                self.hint(note, false);
            }
        }
        false
    }

    /// 框开着时的一个键：`←` `→`、`Tab` `Shift+Tab` 挪（到头停），`Enter` 按，`Esc` 取消。
    pub(super) fn shutdown_key(&mut self, button: usize, key: KeyEvent) {
        let button = match key.code {
            KeyCode::Left | KeyCode::BackTab => STOP,
            KeyCode::Right | KeyCode::Tab => CANCEL,
            KeyCode::Enter => return self.shutdown_press(button),
            KeyCode::Esc => return self.shutdown_press(CANCEL),
            _ => button,
        };
        self.boxes.panel = Some(Panel::Shutdown { button });
    }

    /// 按下一个按钮。框开着的时候核心可能已经断了、被别处停了：再看一次。
    fn shutdown_press(&mut self, button: usize) {
        self.boxes.panel = None;
        if button != STOP || !self.can_stop() {
            return;
        }
        self.talk.transcript.link = Link::Stopping;
        self.link.core.send(Command::Ask {
            tag: SHUTDOWN_TAG,
            method: "core.stop",
            params: serde_json::json!({}),
        });
    }

    /// 点在框里：点中哪个按钮就按它。交回点没点在框上。
    pub(super) fn shutdown_click(&mut self, at: Position, press: bool) -> bool {
        if !matches!(self.boxes.panel, Some(Panel::Shutdown { .. }))
            || !self.screen.areas.menu.contains(at)
        {
            return false;
        }
        let hit = self.button_at(at, &self.config.text.shutdown.buttons);
        if let Some(button) = hit.filter(|_| press) {
            self.shutdown_press(button);
        }
        true
    }

    /// 停核心的回应归这里（交回 `true`）：答应了的接着等它断线，拒了的说原因、照常用。断了线就是停好了，退出；回应没送到就
    /// 断了的一样（核心收到就停，同 `miyu core stop`）。
    pub(super) fn shutdown_update(&mut self, update: &Update) -> bool {
        match update {
            Update::Disconnected if self.talk.transcript.link == Link::Stopping => {
                self.quit = true;
                false
            }
            Update::Answer { tag, result } if *tag == SHUTDOWN_TAG => {
                if let Err(refusal) = result {
                    self.talk.transcript.link = Link::Ready;
                    let failed = &self.config.text.shutdown.failed;
                    let note = failed.replace("{reason}", &refusal.message);
                    self.hint(note, false);
                }
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests;
