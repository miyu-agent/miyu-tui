//! `/sessions`（同终端界面「会话列表」，列表、筛、画法用它的 `session_list`）：选一个当终端会话（`session.set_terminal`），
//! 之后在 shell 里说的话进它。只换指向：置顶、删除这些到终端界面去做。

use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::text::Line;
use serde_json::json;

use super::{Picked, Picker, result};
use crate::config::Config;
use crate::core::{Command, Core, SessionInfo, Update};
use crate::session_list::{SessionList, short};
use crate::shellhook::say::turn::Turn;
use crate::shellhook::words::{Words, fill};
use crate::ui::Chrome;

/// 指过去那一问的编号。
const POINT_TAG: u64 = 91;

/// `/sessions` 的列表。
pub struct SessionsPick {
    list: SessionList,
    words: Words,
}

impl SessionsPick {
    pub fn new(words: &Words) -> Self {
        Self {
            list: SessionList::default(),
            words: words.clone(),
        }
    }
}

impl Picker for SessionsPick {
    fn needs_session(&self) -> bool {
        false
    }

    fn start(&mut self, core: &Core) {
        core.send(Command::ListSessions);
    }

    fn core(&mut self, update: &Update, _turn: &Turn) {
        if let Update::Sessions(all) = update {
            self.list.replace(pickable(all));
        }
    }

    fn ready(&mut self, _turn: &mut Turn, _core: &Core, _config: &Config) -> Picked {
        Picked::Stay
    }

    fn typing(&self) -> bool {
        self.list.typing
    }

    fn key(&mut self, key: KeyEvent, turn: &mut Turn, core: &Core, config: &Config) -> Picked {
        // 搜索那一截照终端界面（按键模式按 `/` 才搜，`list_search`）。
        let query = self.list.query.clone();
        match crate::list_search::key(config.layout.vim, &mut self.list.typing, &query, key) {
            crate::list_search::Step::Query(query) => {
                self.list.typed(query);
                return Picked::Stay;
            }
            crate::list_search::Step::Kept => return Picked::Stay,
            crate::list_search::Step::Pass => {}
        }
        match key.code {
            KeyCode::Esc => return Picked::Done(None),
            KeyCode::Up => self.list.step(false),
            KeyCode::Down => self.list.step(true),
            KeyCode::Enter => {
                let Some(picked) = self.list.picked().cloned() else {
                    return Picked::Stay;
                };
                if turn.transcript.session.as_deref() != Some(picked.session.as_str()) {
                    core.send(Command::Ask {
                        tag: POINT_TAG,
                        method: "session.set_terminal",
                        params: super::fresh::with_key(
                            json!({ "session": picked.session }),
                            turn.terminal.key.as_deref(),
                        ),
                    });
                }
                return Picked::Done(Some(result(&fill(
                    &self.words.slash_sessions,
                    &[("title", &switched_name(&picked))],
                ))));
            }
            _ => {}
        }
        Picked::Stay
    }

    fn view(
        &self,
        turn: &Turn,
        config: &Config,
        width: u16,
        max: usize,
    ) -> (Chrome, Vec<Line<'static>>) {
        let here = std::env::current_dir()
            .map(|d| d.to_string_lossy().into_owned())
            .unwrap_or_default();
        let marks = crate::ui::session_list::Marks {
            current: turn.transcript.session.as_deref(),
            asking: &[],
            unseen: None,
        };
        let (chrome, lines, _) =
            crate::ui::session_list::lines(&self.list, marks, &here, config, width, max, 0);
        // 提示只写 shell 里有的键：勾选、置顶、删除到终端界面去做（照 `/model` 的几句，按键模式、在搜的各一句）。
        let texts = &config.text.model_panel;
        let hint = crate::list_search::hint(
            config.layout.vim,
            self.list.typing,
            &texts.hint,
            &texts.hint_vim,
            &texts.searching,
        );
        (chrome.hint(hint), lines)
    }
}

/// 能选来当终端会话的：列进来的场所会话（核心 VL-1）只能看、往里说不了话，不列。
fn pickable(all: &[SessionInfo]) -> Vec<SessionInfo> {
    let local = all.iter().filter(|s| s.listed_by.is_none());
    local.cloned().collect()
}

/// 切过去的提示里写的名字：同列表那一行（`SessionInfo::name`，没标题的是第一句话开头），都没有的才写短编号
/// （2026-12-07 验收：列表上写「你好」，原来提示只认标题、退回成「#261b9f69」）。
fn switched_name(info: &SessionInfo) -> String {
    info.name()
        .map_or_else(|| format!("#{}", short(&info.session)), str::to_owned)
}

#[cfg(test)]
mod tests;
