//! 后台命令、子代理（蓝图 `tui.md`「后台命令、子代理和侧边栏」）：演示命令起假的、到点推一步、
//! 结束的在正文里出通知；焦点往下走、后台面板的按键和鼠标。

use std::time::{Duration, Instant};

use ratatui::crossterm::event::{KeyCode, KeyEvent, MouseEvent, MouseEventKind};
use ratatui::layout::Position;

use super::App;
use crate::core::Command;
use crate::focus::{Button, Focus, Stops};
use crate::jobs::PanelItem;

/// 开着的面板：和命令列表同一个位置（第 3 条）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    /// 后台面板：选中第几行、点开了哪一条（编号）、结束了的收起来的展开了没有。
    Background {
        /// 选中第几行（`Board::panel_items` 的第几个）。
        selected: usize,
        /// 点开的那一条的编号。
        open: Option<u64>,
        /// 结束了的多于一条时收起来的，展开了。
        all: bool,
    },
    /// 帮助（`/help`）：往下滚了几行。
    Help {
        /// 往下滚了几行。
        scroll: usize,
    },
    /// 界面语言（`/language`）：选中第几种。
    Language {
        /// 选中语言表里的第几种。
        selected: usize,
    },
    /// 导出（`/export`，`export.rs`）：选中第几行；第几步、估的在 [`App::boxes`](super::App) 的 `export` 上。
    Export {
        /// 选中第几行。
        selected: usize,
    },
    /// 配色（`/theme`）：选中第几种；列哪几种、打开以前用的哪种在 [`App::boxes`](super::App) 的 `theme_box` 上。
    Theme {
        /// 选中第几种。
        selected: usize,
    },
    /// 会话列表（`/sessions`）：列表的状态在 [`App::session_list`](super::App) 上。
    Sessions,
    /// 换模型（`/model`）：框的状态在 [`App::model_list`](super::App) 上。
    Models,
    /// 思考强度（`/effort`）：选中第几行（第 0 行默认）；几级在 [`App::efforts`](super::App) 上。
    Effort {
        /// 选中第几行。
        selected: usize,
    },
    /// 新会话的人格框、预设框：哪一样、选中第几个。
    Pick {
        /// 人格还是预设。
        kind: super::new_session::Kind,
        /// 选中第几个。
        selected: usize,
    },
    /// 前缀要变：问「直接发送」「压缩上下文并发送」「取消」，停在第几个按钮（`prefix_ask.rs`）。
    Prefix {
        /// 停在第几个按钮。
        button: usize,
    },
    /// `/shutdown`：问「停止并退出」「取消」，停在第几个按钮（`shutdown.rs`）。
    Shutdown {
        /// 停在第几个按钮。
        button: usize,
    },
    /// 从框进去改了正在用的人格、预设、存成了：问要不要压缩（`pick_edit.rs`）。回到哪个框、停哪一行，光标在不在「是」。
    Changed {
        /// 人格还是预设。
        kind: super::new_session::Kind,
        /// 回框停第几个。
        selected: usize,
        /// 光标在「是」。
        yes: bool,
    },
    /// 会话状态（`/status`，`status.rs`）：往下滚了几行。
    Status {
        /// 往下滚了几行。
        scroll: usize,
    },
    /// 工具（`/tool-list`，`tool_list.rs`）：往下滚了几行；读回来的在 `boxes.tools` 上。
    Tools {
        /// 往下滚了几行。
        scroll: usize,
    },
    /// 上下文（`/context`，`context_box.rs`）：往下滚了几行；读回来的在 `boxes.context` 上。
    Context {
        /// 往下滚了几行。
        scroll: usize,
    },
    /// 用量（`/usage`）：第几页、往下滚了几行、热度图照花费（`t`）；读回来的在 [`App::usage`](super::App) 上。
    Usage {
        /// 第几页：总览、最近 30 天、按模型、按会话。
        tab: usize,
        /// 往下滚了几行。
        scroll: usize,
        /// 热度图照花费分档，不照 token。
        money: bool,
    },
}

impl App {
    /// 到点了：读一次后台命令的输出，接着读还在跑的 `!` 命令的输出（`shell_live.rs`）。
    pub(super) fn advance_jobs(&mut self) {
        self.poll_output();
        self.poll_shell();
    }

    /// 下一次该重画的时刻：有在跑的后台任务，每秒重画一次（用时在走）。
    pub(super) fn jobs_deadline(&self) -> Option<Instant> {
        // 每一份任务表都算：切进孙辈时它自己那一行在派它的子会话的表里（叫醒的孙辈也是，`jobs/woken.rs`）。
        let running = self.talk.boards().any(crate::jobs::Board::busy);
        running.then(|| Instant::now() + Duration::from_secs(1))
    }

    /// 停掉一条在跑的后台任务：交给核心（`job.stop`），结束的回报来了再出通知。
    fn stop_job(&mut self, id: u64) {
        if let Some(job) = super::sessions::job_of(&self.talk.board, id).filter(|j| j.running()) {
            self.link.core.send(Command::Stop {
                session: None,
                job: job.job.clone(),
            });
        }
    }

    /// 打开按钮的面板。
    fn open(&mut self, button: Button) {
        self.boxes.panel = Some(match button {
            Button::Background => Panel::Background {
                selected: 0,
                open: None,
                all: false,
            },
        });
    }

    /// 按键先归面板、框下面那一行的按钮、子代理状态行（第 2–6 条）；归了它们返回 `true`。
    /// 输入框空着时按 `↓`，焦点往下走。
    pub(super) fn jobs_key(&mut self, key: KeyEvent, menu_open: bool) -> bool {
        if let Some(panel) = self.boxes.panel {
            self.panel_key(panel, key);
            return true;
        }
        let buttons = self.seen().footer_buttons();
        let stops = Stops {
            buttons: &buttons,
            agents: self.seen().agent_stops(),
        };
        let focus = self.typing.focus.settle(stops);
        self.typing.focus = match (focus, key.code) {
            (Focus::Input, KeyCode::Down) if self.typing.input.editor.is_empty() && !menu_open => {
                focus.down(stops)
            }
            (Focus::Input, _) => return false,
            (_, KeyCode::Down) => focus.down(stops),
            (_, KeyCode::Up) => focus.up(stops),
            (_, KeyCode::Left) => focus.side(stops, false),
            (_, KeyCode::Right) => focus.side(stops, true),
            (_, KeyCode::Esc) => Focus::Input,
            (Focus::Footer(b), KeyCode::Enter) => {
                self.open(b);
                focus
            }
            // 第 0 行回主会话，别的切进那个子代理的会话（「切进子会话」第 1、4 条）；焦点留在这一行
            // （2026-09-30 项目主人：原来切完回输入框）。
            (Focus::Agent(0), KeyCode::Enter) => {
                self.leave_child();
                focus
            }
            (Focus::Agent(i), KeyCode::Enter) => {
                self.enter_agent(i - 1);
                focus
            }
            // 选中的子代理按 x：停掉它（主会话那一行、报完了的不管）。照派它的那个会话停（列的是一棵树，「切进子会话」第 6 条）。
            // 停了以后这一行不在了的（不在正在看的这一路上），焦点回主会话那一行：原来落到滑上来的那一行，再按一次 x 停错了
            // （2026-12-07）；还在的（正在看它、留着写「已停止」）照旧停在它上面。主会话那一行按 x 不管、焦点不动（原来当成打字，
            // x 落进输入框）。
            (Focus::Agent(i), KeyCode::Char('x')) => {
                let listed = self.talk.listed_agents();
                let stop = i
                    .checked_sub(1)
                    .and_then(|row| listed.get(row))
                    .filter(|row| row.job.running())
                    .map(|row| (row.owner.clone(), row.job.job.clone(), row.open));
                match stop {
                    Some((session, job, stays)) => {
                        self.stop_agent(Some(session), job);
                        if stays { focus } else { Focus::Agent(0) }
                    }
                    None => focus,
                }
            }
            // 别的键：焦点回输入框，字照打进去。
            _ => {
                self.typing.focus = Focus::Input;
                return false;
            }
        };
        self.follow_agent_focus();
        focus != Focus::Input || self.typing.focus != Focus::Input
    }

    /// 面板开着时的按键。
    fn panel_key(&mut self, panel: Panel, key: KeyEvent) {
        let (selected, open, all) = match panel {
            Panel::Background {
                selected,
                open,
                all,
            } => (selected, open, all),
            Panel::Help { scroll } => return self.help_key(scroll, key),
            Panel::Language { selected } => return self.language_key(selected, key),
            Panel::Export { selected } => return self.export_key(selected, key),
            Panel::Theme { selected } => return self.theme_key(selected, key),
            Panel::Sessions => return self.sessions_key(key),
            Panel::Models => return self.models_key(key),
            Panel::Effort { selected } => return self.effort_key(selected, key),
            Panel::Usage { tab, scroll, money } => {
                return self.usage_key((tab, scroll, money), key);
            }
            Panel::Pick { kind, selected } => return self.pick_key(kind, selected, key),
            Panel::Status { scroll } => return self.status_key(scroll, key),
            Panel::Tools { scroll } => return self.tool_list_key(scroll, key),
            Panel::Context { scroll } => return self.context_key(scroll, key),
            Panel::Changed {
                kind,
                selected,
                yes,
            } => return self.changed_key((kind, selected, yes), key),
            Panel::Prefix { button } => return self.prefix_key(button, key),
            Panel::Shutdown { button } => return self.shutdown_key(button, key),
        };
        let items = self.talk.board.panel_items(all);
        let at = |selected| {
            Some(Panel::Background {
                selected,
                open,
                all,
            })
        };
        match key.code {
            KeyCode::Up => self.boxes.panel = at(selected.saturating_sub(1)),
            KeyCode::Down => {
                self.boxes.panel = at((selected + 1).min(items.len().saturating_sub(1)))
            }
            KeyCode::Enter => self.pick_item(selected),
            KeyCode::Char('x') => {
                if let Some(PanelItem::Job(id)) = items.get(selected) {
                    self.stop_job(*id);
                }
            }
            KeyCode::Esc => self.boxes.panel = None,
            _ => {}
        }
    }

    /// 后台面板里选了第几行：一条命令点开、收起（一次只开一条，点开时马上读一次输出）；收起来的那一行展开，展开以后
    /// 最后那一行收起，选中的跟着它走。
    fn pick_item(&mut self, index: usize) {
        let Some(Panel::Background { open, all, .. }) = self.boxes.panel else {
            return;
        };
        let item = self.talk.board.panel_items(all).get(index).copied();
        let (open, all) = match item {
            Some(PanelItem::Job(id)) => ((open != Some(id)).then_some(id), all),
            Some(PanelItem::More(_) | PanelItem::Less) => (open, !all),
            None => return,
        };
        let selected = match item {
            Some(PanelItem::Job(_)) => index,
            _ => self.talk.board.panel_items(all).len().saturating_sub(1),
        };
        self.boxes.panel = Some(Panel::Background {
            selected,
            open,
            all,
        });
        self.poll_output();
    }

    /// 鼠标先归框下面那一行的按钮、面板、子代理状态行；归了它们返回 `true`。
    pub(super) fn jobs_mouse(&mut self, mouse: MouseEvent, at: Position) -> bool {
        if self.help_mouse(mouse, at)
            || self.language_mouse(mouse, at)
            || self.theme_mouse(mouse, at)
            || self.sessions_mouse(mouse, at)
            || self.models_mouse(mouse, at)
            || self.effort_mouse(mouse, at)
        {
            return true;
        }
        let press = matches!(mouse.kind, MouseEventKind::Down(_));
        let areas = self.screen.areas;
        if self.sidebar_mouse(mouse, at) {
            return true;
        }
        // 抽屉开着时子代理状态行照画，但悬停不亮、点了不切、滚了不动（2026-12-07 主人经 LiteMiyu 转来：抽屉开着时底下那几样
        // 「容易误触」，照 LiteMiyu 同一天的改法）。
        let over_agents = areas.agents.contains(at);
        if over_agents && self.talk.drawers.open() {
            self.screen.agents_hover = None;
            return true;
        }
        self.screen.agents_hover = over_agents.then(|| usize::from(at.y - areas.agents.y));
        // 侧边栏的短编号：点了复制完整的会话编号（第 7 条）。
        if areas.session_id.contains(at) {
            if press && let Some(session) = self.talk.transcript.session.clone() {
                self.copy(&session);
            }
            return true;
        }
        // 输入框右边的麦克风：点了开始听、再点停（设计 20 第七节，`voice.rs`）。
        if areas.mic.contains(at) {
            if press {
                self.voice_input();
            }
            return true;
        }
        // 用量那一格：「压缩」同 `/compact`，别处开 `/context`（「框下面那一行」用量那一格）。
        if areas.compact.contains(at) {
            if press {
                self.compact(None);
            }
            return true;
        }
        if areas.usage_cell.contains(at) {
            if press {
                self.open_context();
            }
            return true;
        }
        for (rect, button) in [(areas.button, Button::Background)] {
            if rect.contains(at) {
                if press {
                    self.open(button);
                }
                return true;
            }
        }
        if let Some(row) = self.screen.agents_hover {
            // 第 0 行是空行，第 1 行是主会话，子代理从第 2 行起：点了切过去（「切进子会话」第 1、4 条）；滚轮滚露着的那一截
            // （`agent_window.rs`，2026-12-07）。
            match mouse.kind {
                MouseEventKind::ScrollUp | MouseEventKind::ScrollDown => {
                    self.scroll_agents(mouse.kind == MouseEventKind::ScrollDown);
                }
                _ if !press => {}
                _ if row == 1 => self.leave_child(),
                _ => {
                    if let Some(index) = self.agent_at_row(row) {
                        self.enter_agent(index);
                    }
                }
            }
            return true;
        }
        if self.prefix_click(at, press) || self.shutdown_click(at, press) {
            return true;
        }
        if let Some(Panel::Background { open, all, .. }) = self.boxes.panel
            && areas.menu.contains(at)
        {
            // 点在框的边上不算点中哪一条（「斜杠命令列表」第 3 条）。
            let row = at.y.checked_sub(areas.menu_text.y).map(usize::from);
            let index = row.and_then(|row| self.screen.panel_rows.get(row).copied().flatten());
            if let Some(index) = index.filter(|_| areas.menu_text.contains(at)) {
                self.boxes.panel = Some(Panel::Background {
                    selected: index,
                    open,
                    all,
                });
                if press {
                    self.pick_item(index);
                }
            }
            return true;
        }
        false
    }

    /// 侧边栏里按下、拖、松开：拖了是选字，只点不拖的照点的来（点编号复制完整编号、点「最近会话」的一行切过去）；
    /// 在别处按下，侧边栏的选区作废（`tui.md`「后台命令、子代理和侧边栏」第 7 条）。
    fn sidebar_mouse(&mut self, mouse: MouseEvent, at: Position) -> bool {
        let areas = self.screen.areas;
        let inside = areas.sidebar.contains(at);
        match mouse.kind {
            MouseEventKind::Down(_) if inside => {
                self.screen.side_select.press(at.x, at.y);
                true
            }
            MouseEventKind::Down(_) => {
                self.screen.side_select.clear();
                false
            }
            MouseEventKind::Drag(_) if self.screen.side_select.pressing() => {
                self.screen.side_select.drag(at.x, at.y);
                true
            }
            MouseEventKind::Up(_) if self.screen.side_select.pressing() => {
                if self.screen.side_select.release() {
                    if areas.session_id.contains(at)
                        && let Some(session) = self.talk.transcript.session.clone()
                    {
                        self.copy(&session);
                    } else if areas.recent.contains(at) {
                        self.recent_clicked(at.y - areas.recent.y);
                    } else if areas.jumps.contains(at) {
                        self.jump_clicked(at.y - areas.jumps.y);
                    } else if areas.files.contains(at) {
                        self.files_clicked(at.y - areas.files.y);
                    }
                } else {
                    let text = self.screen.side_select.text();
                    if !text.is_empty() {
                        self.copy(&text);
                    }
                }
                true
            }
            _ => false,
        }
    }

    /// 鼠标该不该是手：悬停在链接、输入框里的附件块、框下面那一行的按钮、子代理那几行上。
    pub fn pointing(&self) -> bool {
        let over = |r: ratatui::layout::Rect| self.screen.pointer.is_some_and(|p| r.contains(p));
        // 「文件修改」那一页归它自己的两处：路径、列表的一行。对话各块的位置是打开以前的，不算。
        if self.boxes.files_page.is_some() {
            let page = &self.screen.files_page;
            return over(page.path) || over(page.list);
        }
        // 正文里能点的（收起那一行、一步、撤销那一行、能点开的通知）也算（`tui.md`「鼠标」）。
        self.screen.view.hover_link.is_some()
            || self.screen.view.hover.is_some()
            // 配置页包页面那一行的上游（`settings/mouse.rs`）。
            || self.boxes.settings.as_ref().is_some_and(crate::settings::Settings::over_link)
            || self.typing.input.hovered_attachment().is_some()
            || over(self.screen.areas.button)
            // 输入框外面右边的麦克风（点了开始、停止语音输入；2026-11-13 主人 1113 初验第 3 条：悬停没变成手）。
            || over(self.screen.areas.mic)
            || over(self.screen.areas.usage_cell)
            || over(self.screen.areas.compact)
            || over(self.screen.areas.session_id)
            || over(self.screen.areas.recent)
            || over(self.screen.areas.jumps)
            || over(self.screen.areas.files)
            || over(self.screen.areas.pinned)
            || over(self.screen.areas.bottom)
            // 正文的滚动条（`body_view.rs`）。
            || self.screen.view.bar_hover
            // 排着队的话点了能撤回（`takeback.rs`）。
            || self.queued_row().and_then(|row| self.withdrawable(row)).is_some()
            // 「还有 N 个」那一行点不动（2026-12-07）。
            || (self.screen.agents_hover.and_then(|r| self.agent_at_row(r)).is_some()
                && !self.talk.drawers.open())
            || self
                .screen
                .widget_spots
                .iter()
                .any(|s| s.clickable() && over(s.rect))
    }
}
