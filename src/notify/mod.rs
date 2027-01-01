//! 系统通知（蓝图 `tui.md`「系统通知」）：终端不在前台时，回答好了、出错了、在等你确认或回答，弹一条通知、响一声；
//! 在 herdr 里把在做、在等、空闲报给它；状态和恢复命令另照公开的协议写给终端（`program_status.rs`、`program_resume.rs`）。
//!
//! 弹不弹、怎么弹、响不响由 [`plan`] 定（纯函数，好测）；[`Notifier`] 记着终端在不在前台，照它做。要写给终端的转义
//! 序列攒着，主循环画完一帧再写出去（[`Notifier::flush`]）。

mod click;
pub mod herdr;
mod icon;
mod mac_app;
// 吉祥物画成的图标：2026-11-10 项目主人定「无人格没有头像」以后没有通知用它，先留着只在测试里编，等拍板删。
#[cfg(test)]
mod mascot_icon;
mod osc;
mod program_resume;
mod program_status;
mod resume_command;
mod sound;
mod system;
mod waiting;

use std::io::{self, Write};
use std::path::PathBuf;

use crate::config::{NotifyLook, NotifyTexts};
pub use click::{Clicked, Wake, clicked};
pub use mac_app::settled;
pub use program_resume::TOKEN as RESUME_TOKEN;
pub use program_status::{CLEAR as CLEAR_STATUS, State, Wait};
pub use system::guard;

/// 通知从哪条路出去（第 4 条）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// kitty 的 OSC 99：点一下跳回窗口，前台不前台 kitty 自己判。
    Kitty,
    /// iTerm2、WezTerm、ghostty 认的 OSC 9。
    Osc9,
    /// 交给系统：`notify-send`、Miyu.app（没有的 `osascript`）、Toast。
    System,
}

impl Route {
    /// 照环境变量认。在 tmux、herdr 里 OSC 过不去（tmux 不转，herdr 吞掉），交给系统。
    pub fn detect(var: &impl Fn(&str) -> Option<String>, osc9_programs: &[String]) -> Self {
        let has = |name: &str| var(name).is_some_and(|v| !v.is_empty());
        if has("TMUX") || var("HERDR_ENV").as_deref() == Some("1") {
            return Route::System;
        }
        if var("TERM").as_deref() == Some("xterm-kitty") || has("KITTY_WINDOW_ID") {
            return Route::Kitty;
        }
        let program = var("TERM_PROGRAM").unwrap_or_default();
        if osc9_programs.contains(&program) {
            return Route::Osc9;
        }
        Route::System
    }
}

/// 要通知的一件事（第 1、3 条）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// 一轮回答完了。
    Replied,
    /// 这一轮出错了。
    Failed,
    /// 在等你确认。
    Approving,
    /// 在等你回答。
    Asking,
}

/// 这一条通知是哪位人格的（「系统通知」第 3 条，2026-11-10 项目主人：通知照会话的人格来）：标题写它的名字，有头像的带头像，
/// 没头像的不带图标。无人格的会话没有这一份：标题写程序名，图标照旧用吉祥物画成的。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Who {
    /// 照连接语言挑好的名字（没有的是编号）。
    pub name: String,
    /// 头像存下来的文件；没有头像、还没存下来的是 `None`。
    pub avatar: Option<PathBuf>,
}

/// 通知的图标：人格的头像、不带（人格没头像、无人格的会话、没有会话的通知）。
#[derive(Debug, Clone, Copy)]
enum Face<'a> {
    Avatar(&'a std::path::Path),
    Bare,
}

/// 这一次怎么做。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    /// 弹通知走哪条路；不弹是 `None`。
    pub route: Option<Route>,
    /// 响一声。
    pub sound: bool,
}

/// 弹不弹、怎么弹、响不响（第 2、4、5 条）。`focused` 是终端报的在不在前台，一次都没报过是 `None`（当在前台）。
/// kitty 不管在不在前台都交给它（`o=unfocused` 它自己判），别的只在报过「离开」时弹；响只在报过「离开」时，
/// 在 herdr 里仍弹桌面通知，声音由 herdr 发出。
pub fn plan(look: &NotifyLook, route: Route, focused: Option<bool>, in_herdr: bool) -> Plan {
    if !look.enabled {
        return Plan {
            route: None,
            sound: false,
        };
    }
    let away = focused == Some(false);
    Plan {
        route: (route == Route::Kitty || away).then_some(route),
        sound: look.sound && away && !in_herdr,
    }
}

/// 别的会话来的（后台的会话做完了、别的会话在问，2026-11-02 项目主人：在前台也弹，不响）：在前台也弹，响照 [`plan`]。
/// 正在看的会话在屏幕上，别的会话不在，前台不前台挡不住要看它的理由。
pub fn plan_elsewhere(
    look: &NotifyLook,
    route: Route,
    focused: Option<bool>,
    in_herdr: bool,
) -> Plan {
    Plan {
        route: look.enabled.then_some(route),
        sound: plan(look, route, focused, in_herdr).sound,
    }
}

/// 界面这一边的通知：记着终端在不在前台，照 [`plan`] 弹、响，报给 herdr。
pub struct Notifier {
    look: NotifyLook,
    texts: NotifyTexts,
    route: Route,
    focused: Option<bool>,
    herdr: Option<herdr::Herdr>,
    status: program_status::ProgramStatus,
    /// 终端给了令牌的才有。
    resume: Option<program_resume::ProgramResume>,
    /// 攒着的状态、恢复命令：和通知分开放，通知弹没弹只看 `outbox`。
    reports: Vec<String>,
    /// 提示音写到哪个目录；找不到缓存目录的不响。
    sounds: Option<PathBuf>,
    /// kitty 通知的编号：同一个界面的新通知顶掉旧的。
    id: String,
    outbox: Vec<String>,
    /// 通知的图标写到哪个目录（缓存目录下 `tui/notify`）；找不到缓存目录的不带图标。
    icons: Option<PathBuf>,
    /// 这一条通知是哪个会话的：会话标题（接在正文前面）、人格（标题写它的名字，没有的写 `texts.title`；第 3 条）。
    title: Option<String>,
    who: Option<Who>,
    /// 点了的通知要切过去的会话（第 8 条，`click.rs`）。
    clicked: Clicked,
    /// 等点击的 `notify-send`：丢掉（界面退出）时全部结束（`waiting.rs`）。
    waiting: waiting::Waiting,
    /// macOS 上经 Miyu.app 弹（`mac_app.rs`）；别的平台没有。
    mac_app: Option<mac_app::MacApp>,
}

impl Notifier {
    /// 照环境变量认终端和 herdr。`sounds` 是提示音写到哪个目录。
    pub fn new(
        look: NotifyLook,
        texts: NotifyTexts,
        var: impl Fn(&str) -> Option<String>,
        sounds: Option<PathBuf>,
    ) -> Self {
        let icons = sounds
            .as_deref()
            .and_then(std::path::Path::parent)
            .map(|tui| tui.join("notify"));
        let route = Route::detect(&var, &look.osc9_programs);
        Self {
            route,
            focused: None,
            herdr: herdr::Herdr::detect(&var),
            status: program_status::ProgramStatus::default(),
            resume: program_resume::ProgramResume::detect(&var),
            reports: Vec::new(),
            sounds,
            id: format!("miyu-{}", std::process::id()),
            outbox: Vec::new(),
            icons,
            title: None,
            who: None,
            clicked: Clicked::default(),
            waiting: waiting::Waiting::default(),
            mac_app: mac_app::MacApp::here(&var),
            look,
            texts,
        }
    }

    /// 终端报了在不在前台。
    pub fn focus(&mut self, focused: bool) {
        self.focused = Some(focused);
    }

    /// 状态变了：写给终端，在 herdr 里的另报给它。
    pub fn state(&mut self, state: State) {
        if let Some(herdr) = self.herdr.as_mut() {
            herdr.report(state);
        }
        self.reports.extend(self.status.report(state));
    }

    /// 人真退出了：在 herdr 里的退还窗格，终端记着的恢复命令清掉（挂断、被信号结束的不叫，留着恢复命令）。
    pub fn quit(&mut self) {
        if let Some(herdr) = self.herdr.as_mut() {
            herdr.release();
        }
        self.reports
            .extend(self.resume.as_ref().map(|resume| resume.clear()));
    }

    /// 主会话变了：更新恢复命令，空会话清除旧绑定。
    pub fn session(&mut self, session: Option<&str>) {
        if let Some(herdr) = self.herdr.as_mut() {
            herdr.session(session);
        }
        let resume = self.resume.as_mut();
        self.reports
            .extend(resume.and_then(|resume| resume.session(session)));
    }

    /// 终端让出去又拿回来了（编辑器、Ctrl+Z）：状态、恢复命令再写一遍，那边可能清掉、换掉了。
    pub fn again(&mut self) {
        self.reports.extend(self.status.again());
        self.reports
            .extend(self.resume.as_ref().and_then(|resume| resume.again()));
    }

    /// 接下来的通知是哪个会话的：会话标题、会话的人格（无人格的是 `None`：标题写程序名，不带图标）。
    pub fn about(&mut self, title: Option<String>, who: Option<Who>) {
        self.title = title.filter(|t| !t.trim().is_empty());
        self.who = who;
    }

    /// 出了一件要通知的事：标题是人格的名字（无人格的写程序名），正文是会话标题接为什么，图标照人格（第 3 条）。
    pub fn tell(&mut self, event: Event) {
        let body = self.reason(event);
        let (title, who) = (self.title.clone(), self.who.clone());
        self.tell_as((title, who.as_ref()), &body, (None, false));
    }

    /// 这件事为什么（正文的后半）。
    fn reason(&self, event: Event) -> String {
        match event {
            Event::Replied => self.texts.replied.clone(),
            Event::Failed => self.texts.failed.clone(),
            Event::Approving => self.texts.approving.clone(),
            Event::Asking => self.texts.asking.clone(),
        }
    }

    /// 别的会话在问（[`plan_elsewhere`]）：同 [`Notifier::tell`]，在前台也弹。
    pub fn tell_elsewhere(&mut self, event: Event) {
        let body = self.reason(event);
        let (title, who) = (self.title.clone(), self.who.clone());
        self.tell_as((title, who.as_ref()), &body, (None, true));
    }

    /// 给人的通知（核心 J-3 中，第 8 条）：`about` 是那个会话的标题、人格（没有会话的两样都空），照 [`Notifier::tell`] 的写法。
    /// 带了 `session` 的点了切过去。
    pub fn tell_notice(
        &mut self,
        about: (Option<String>, Option<&Who>),
        body: &str,
        session: Option<String>,
    ) {
        self.tell_as(about, body, (session, false));
    }

    /// 扩展发来的通知（核心 VL-1，第 8 条子条）：标题是包的名字（空的写程序名），正文是那一句；不带图标，点了不切。
    pub fn tell_package(&mut self, title: &str, body: &str) {
        let title = Some(title.trim())
            .filter(|t| !t.is_empty())
            .map_or_else(|| self.texts.title.clone(), str::to_string);
        self.send((&title, body), None, (None, false));
    }

    /// 后台的会话做完了（[`plan_elsewhere`]）：同 [`Notifier::tell_notice`]，在前台也弹。
    pub fn tell_finished(
        &mut self,
        about: (Option<String>, Option<&Who>),
        body: &str,
        session: String,
    ) {
        self.tell_as(about, body, (Some(session), true));
    }

    /// 照会话标题、人格写好标题、正文、图标再弹：标题是人格的名字（无人格的写程序名）；会话有标题的接在正文前面
    /// （`texts.titled`）；图标有头像的用头像，人格没头像的、无人格的都不带（2026-11-10 项目主人：「无人格没有头像」）。
    fn tell_as(
        &mut self,
        (title, who): (Option<String>, Option<&Who>),
        reason: &str,
        how: (Option<String>, bool),
    ) {
        let (head, body, face) = shape(&self.texts, (title.as_deref(), who), reason);
        let avatar = match face {
            Face::Avatar(avatar) => Some(avatar.to_path_buf()),
            Face::Bare => None,
        };
        self.send((&head, &body), avatar, how);
    }

    /// 照 [`plan`] 弹、响，别的会话来的（`elsewhere`）照 [`plan_elsewhere`]。`session` 是点了切过去的会话：kitty 要它
    /// 回话，`notify-send` 带动作等着。
    fn send(
        &mut self,
        (title, body): (&str, &str),
        avatar: Option<PathBuf>,
        (session, elsewhere): (Option<String>, bool),
    ) {
        // 标题是会话标题、正文有时带模型写的字：图格字、标签字符这种外来的不进通知（发布前第五批审查 T5-3）。
        let (title, body) = (crate::tabs::printable(title), crate::tabs::printable(body));
        let (title, body) = (title.as_ref(), body.as_ref());
        let judge = if elsewhere { plan_elsewhere } else { plan };
        let plan = judge(&self.look, self.route, self.focused, self.herdr.is_some());
        let icon = || {
            let dir = self.icons.as_deref()?;
            icon::pick(avatar.as_deref()?, dir)
        };
        match plan.route {
            Some(Route::Kitty) => {
                let picture = icon().and_then(|p| std::fs::read(p).ok());
                let clickable = session.as_deref().and_then(click::kitty_id);
                let report = clickable.is_some();
                let id = clickable.unwrap_or_else(|| self.id.clone());
                let seq = osc::kitty(
                    (&id, report, elsewhere),
                    &self.look.app,
                    (title, body),
                    picture.as_deref(),
                );
                self.outbox.push(seq);
            }
            Some(Route::Osc9) => self.outbox.push(osc::osc9(title, body)),
            Some(Route::System) => {
                let picture = icon();
                if let Some(app) = self.mac_app.as_mut() {
                    app.show(title, body, picture, session.as_deref());
                } else {
                    let (program, plain) =
                        system::command(&self.look.app, title, body, picture.as_deref());
                    // 点了打开会话只有 `notify-send` 的 `--action` 等得到（macOS 上的点击由 Miyu.app 自己办，Windows 的 Toast 等不到点）
                    match session.filter(|_| cfg!(all(unix, not(target_os = "macos")))) {
                        // 同一个会话只留最新一条在等，等点击有时限，界面退出时全部结束（`waiting.rs`）。
                        Some(session) => {
                            let clicked = (self.clicked.clone(), session);
                            self.waiting
                                .show(&program, &self.texts.open, plain, clicked);
                        }
                        None => {
                            system::spawn(&program, &plain);
                        }
                    }
                }
            }
            None => {}
        }
        if plan.sound
            && let Some(file) = self.sounds.as_deref().and_then(sound::materialize)
        {
            sound::play(self.look.players.here(), &file);
        }
    }

    /// 点了的通知要叫醒主循环（`click.rs`）。
    pub fn set_wake(&mut self, wake: Wake) {
        self.clicked.set_wake(wake);
    }

    /// 拿走点了的通知要切过去的会话。
    pub fn take_clicked(&self) -> Vec<String> {
        self.clicked.take()
    }

    /// 攒着的写给终端（通知、状态、恢复命令）：画完一帧、退出前叫，一条一次写完，不被别的输出劈开。
    ///
    /// # Errors
    ///
    /// 终端写不进去。
    pub fn flush(&mut self, out: &mut impl Write) -> io::Result<()> {
        for sequence in self.outbox.drain(..).chain(self.reports.drain(..)) {
            out.write_all(sequence.as_bytes())?;
        }
        out.flush()
    }

    /// 拿走攒着的通知（状态、恢复命令不在里面）。
    #[cfg(test)]
    pub fn outbox(&mut self) -> Vec<String> {
        std::mem::take(&mut self.outbox)
    }
}

/// 一条通知的标题、正文、图标怎么定（纯函数，好测；「系统通知」第 3 条，2026-11-10 项目主人）：标题是人格的名字，无人格的写
/// 程序名（`texts.title`）；会话标题不空的接在正文前面；图标人格有头像的是头像，别的（人格没头像、无人格）都不带。
fn shape<'a>(
    texts: &NotifyTexts,
    (title, who): (Option<&str>, Option<&'a Who>),
    reason: &str,
) -> (String, String, Face<'a>) {
    let head = who
        .map(|w| w.name.trim())
        .filter(|n| !n.is_empty())
        .map_or_else(|| texts.title.clone(), str::to_string);
    let body = match title.map(str::trim).filter(|t| !t.is_empty()) {
        Some(title) => texts
            .titled
            .replace("{title}", title)
            .replace("{body}", reason),
        None => reason.to_string(),
    };
    let face = match who {
        Some(Who {
            avatar: Some(avatar),
            ..
        }) => Face::Avatar(avatar),
        _ => Face::Bare,
    };
    (head, body, face)
}

#[cfg(test)]
mod tests;
