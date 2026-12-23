//! 配置页和 App 接在一起（蓝图「配置页」第 1、8、25 条）：`/config` 打开、`--page config` 一起来就打开；开着时按键、鼠标、
//! 粘贴都归它，要发的请求经 `Command::Ask` 交给核心，回应、配置变了、断开连上转给它；关了回到对话，原样不动。

use ratatui::crossterm::event::{
    Event, KeyCode, KeyEventKind, KeyModifiers, MouseButton, MouseEventKind,
};
use ratatui::layout::Position;

use super::App;
use crate::core::{Command, Update};
use crate::settings::{Outcome, Settings};
use crate::transcript::Link;

impl App {
    /// 打开配置页；`standalone` 是照 `--page config` 起来的（主菜单 `Esc` 退出程序）。
    pub fn open_settings(&mut self, standalone: bool) {
        let online = matches!(self.talk.transcript.link, Link::Ready);
        let mut page = Settings::open(standalone, online);
        page.more.service_known = crate::service::program().is_some();
        let (schema, presets) = &self.link.look.settings;
        page.remembered(
            (schema.as_ref(), presets.as_ref()),
            &self.config.text.settings,
        );
        self.boxes.settings = Some(page);
        // 开机启动开没开着：问一次（`settings/service.rs`）。
        self.link.service.run(crate::service::Verb::Status);
        self.send_settings_asks();
    }

    /// `/connect`：直接进「供应商和模型」。
    pub(super) fn open_connect(&mut self) {
        let online = matches!(self.talk.transcript.link, Link::Ready);
        self.boxes.settings = Some(Settings::connect(online));
        self.send_settings_asks();
    }

    /// 配置页攒着的请求发出去。
    pub(super) fn send_settings_asks(&mut self) {
        let Some(page) = self.boxes.settings.as_mut() else {
            return;
        };
        let runs = page.take_service_runs();
        let web = page.more.store.web.take();
        for (tag, method, params) in page.take_asks() {
            self.send_ask(tag, method, params);
        }
        for verb in runs {
            self.link.service.run(verb);
        }
        if let Some((id, name)) = web {
            self.link.backstage.open(id, name);
        }
    }

    /// 后台做好了叫醒主循环：开机启动的命令跑完了交给配置页（`settings/service.rs`）。
    pub fn woken(&mut self) {
        self.clicked_notices();
        self.files_done();
        if let Some(reply) = self.link.service.take()
            && let Some(page) = self.boxes.settings.as_mut()
        {
            page.service_replied(&reply, &self.config.text.settings);
        }
        // 「软件后台」拿到了后台页的网址：用系统的打开方式开（配置页第 43c 条）。
        if let Some(reply) = self.link.backstage.take()
            && let Some(page) = self.boxes.settings.as_mut()
        {
            let opened = reply.url.as_ref().map(|url| crate::open::open(url).is_ok());
            page.store_web(&reply, opened, &self.config.text.settings);
        }
    }

    /// 配置页的滑块停手到点了：存掉、发出去（「配置页」第 33 条子规则）。
    pub(super) fn settings_slide_due(&mut self) {
        let due = self.boxes.settings.as_ref().and_then(|p| p.slide_due());
        if due.is_some_and(|d| d <= std::time::Instant::now())
            && let Some(page) = self.boxes.settings.as_mut()
        {
            page.slide_flush(&self.config.text.settings);
            self.send_settings_asks();
        }
    }

    /// 配置页开着时的一个终端事件。
    pub(super) fn settings_event(&mut self, event: Event) {
        // `Ctrl+V`：先读剪贴板（下面拿着配置页就读不了）。
        let mut clip = match &event {
            Event::Key(key) if key.kind != KeyEventKind::Release && super::is_paste(key) => {
                Some(self.clipboard_words())
            }
            _ => None,
        };
        let Some(page) = self.boxes.settings.as_mut() else {
            return;
        };
        let texts = &self.config.text.settings;
        // 指针挪到哪都记下：上游悬停照它画、指针照它变手（`settings/mouse.rs`）。
        if let Event::Mouse(mouse) = &event {
            let at = Position::new(mouse.column, mouse.row);
            self.screen.pointer = Some(at);
            page.hover = Some(at);
        }
        let outcome = match event {
            Event::Key(key) if key.kind == KeyEventKind::Release => Outcome::Stay,
            // Ctrl+C：照 `--page config` 起来的退出，对话里打开的回对话（草稿丢掉）。
            Event::Key(key)
                if key.modifiers.contains(KeyModifiers::CONTROL)
                    && matches!(key.code, KeyCode::Char('c' | 'd')) =>
            {
                if page.standalone {
                    Outcome::Quit
                } else {
                    Outcome::Back
                }
            }
            Event::Key(_) if clip.is_some() => {
                match clip.take() {
                    Some(Ok(text)) => page.paste(&text),
                    Some(Err(why)) => page.say(why, crate::settings::Tone::Note),
                    None => {}
                }
                Outcome::Stay
            }
            Event::Key(key) => page.key(key, texts),
            Event::Paste(text) => {
                page.paste(&text);
                Outcome::Stay
            }
            Event::Mouse(mouse) => match mouse.kind {
                // 指针挪动：记下来，上游悬停照它画、指针照它变手（`settings/mouse.rs`）。
                MouseEventKind::Down(MouseButton::Left) => {
                    let at = Position::new(mouse.column, mouse.row);
                    let window =
                        std::time::Duration::from_millis(self.config.layout.double_click_ms);
                    page.click(at, window, texts)
                }
                MouseEventKind::ScrollDown => page.key(arrow(KeyCode::Down), texts),
                MouseEventKind::ScrollUp => page.key(arrow(KeyCode::Up), texts),
                _ => Outcome::Stay,
            },
            _ => Outcome::Stay,
        };
        // 从人格框、预设框按 `e` 进来的：详情窗关了就回框（「新会话：人格、工作区」第 2b 条）。
        let outcome = match self.boxes.settings.as_ref() {
            Some(page) if outcome == Outcome::Stay && page.lone_done() => Outcome::Back,
            _ => outcome,
        };
        self.settings_outcome(outcome);
        self.send_settings_asks();
    }

    /// 配置页读到了要交给编辑器的提示词（「配置页」第 40 条）：写临时文件、让出终端，同 Ctrl+G（`compose.rs`）。编辑器
    /// 照 `$VISUAL`、`$EDITOR`，都没有的用 `vi`；Windows 上没有的不开。
    fn open_prompt_editor(&mut self) {
        let Some(page) = self.boxes.settings.as_mut() else {
            return;
        };
        let Some(text) = page.take_prompt() else {
            return;
        };
        let editor = crate::editor::or_default(self.typing.editor.clone());
        match crate::scratch::write("persona", &text) {
            Ok(file) => {
                self.boxes.settings_prompt = Some(file.clone());
                self.typing.edit = Some((editor, file));
            }
            Err(_) => page.prompt_edited(None),
        }
    }

    /// 编辑器退出了：是配置页的提示词就读回来交还配置页、删掉临时文件。交回是不是它。
    pub(super) fn settings_prompt_edited(&mut self) -> bool {
        let Some(file) = self.boxes.settings_prompt.take() else {
            return false;
        };
        let text = std::fs::read_to_string(&file).ok();
        drop(std::fs::remove_file(&file));
        if let Some(page) = self.boxes.settings.as_mut() {
            page.prompt_edited(text);
        }
        self.send_settings_asks();
        true
    }

    /// 关配置页、退出程序。
    fn settings_outcome(&mut self, outcome: Outcome) {
        match outcome {
            Outcome::Stay => {}
            Outcome::Back => {
                let page = self.boxes.settings.take();
                // 配置页里可能换了人格的头像、改了名字：重读人格、预设列表，照新的换（「空会话的首页」第 10 条）。
                self.link.core.send(Command::ListPersonas);
                self.link.core.send(Command::ListPresets);
                // 从人格框、预设框按 `e` 进来的：回框，改了正在用的先问要不要压缩（第 2b 条）。
                let watch = page.as_ref().map(|p| &p.watch);
                self.pick_returned(
                    watch.map_or(&[][..], |w| &w.saved),
                    watch.and_then(|w| w.created.as_ref()),
                );
            }
            Outcome::Quit => self.quit = true,
        }
    }

    /// 核心那边的消息先给配置页看：它的回应归它（交回 `true`），配置变了、断开、连上告诉它，别的照旧往下走。
    pub(super) fn settings_update(&mut self, update: &Update) -> bool {
        let Some(page) = self.boxes.settings.as_mut() else {
            return matches!(update, Update::Answer { .. });
        };
        let texts = &self.config.text.settings;
        let mine = match update {
            Update::Answer { tag, result } => {
                page.answer(*tag, result.clone(), texts);
                // MCP 页要到了授权页：用系统的打开方式开，开不了的状态行把网址写出来（「配置页」第 43b 条）。
                if let Some(url) = page.take_opening()
                    && crate::open::open(&url).is_err()
                {
                    page.open_failed(&url, texts);
                }
                let (schema, presets) = page.more.raw.clone();
                self.note_settings((schema.as_ref(), presets.as_ref()));
                true
            }
            // 装卸了包、MCP 服务变了（登录好了也是）：MCP 页重读服务；照旧往下走，界面重取给人看的字。
            Update::ToolsChanged => {
                page.tools_changed();
                false
            }
            // 模型列表在核心后台变了（核心 V-26）：同配置变了，整份重读。
            Update::ConfigChanged | Update::ModelsChanged => {
                page.changed();
                false
            }
            // 装包的进度：「软件包」正在装的写进预览块（第 43c 条）。
            Update::PackageProgress(progress) => {
                page.store_progress(progress);
                false
            }
            Update::Ready(_) | Update::Reconnected => {
                page.connected();
                false
            }
            Update::Disconnected
            | Update::Failed(_)
            | Update::Down(_)
            | Update::Stopped(_)
            | Update::NoCoreBin
            | Update::Missing(_) => {
                page.disconnected(texts);
                false
            }
            _ => false,
        };
        self.open_prompt_editor();
        self.send_settings_asks();
        mine
    }
}

fn arrow(code: KeyCode) -> ratatui::crossterm::event::KeyEvent {
    ratatui::crossterm::event::KeyEvent::new(code, KeyModifiers::NONE)
}
