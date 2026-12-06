//! 在 shell 里画一轮的那一套（`say` 和后台回报的 `report` 共用）：连核心、原始模式、问终端颜色、读按键、系统通知；主循环
//! 收推送、每一帧刷新活动区，这一轮结束时整段定下来留在滚动区（图纸 `shellhook.md`「怎么印」）。

use std::io::{self, Stdout, Write};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use ratatui::crossterm::event::{
    DisableBracketedPaste, DisableFocusChange, EnableBracketedPaste, EnableFocusChange, Event,
    KeyboardEnhancementFlags, PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
};
use ratatui::text::Line;

use super::look::Look;
use super::paint::Painter;
use super::printed::Printed;
use super::turn::{Incoming, Turn};
use super::view::{Media, Scope, View};
use crate::config::Config;
use crate::core::{Command, Core, EndReason, Head, Start, Update};
use crate::notify::{self, Notifier};

/// 这一轮结束后等多久看核心是不是叫醒她（`turn.rs` 的 `lingering`）：核心是同一刻开的，留够推送路上的时间。
const LINGER: Duration = Duration::from_millis(500);
/// 一个抽屉开着满这么久才画、才弹通知：接上会话时补发来的以前问过又答了的，开一下马上收起，分在两拍里会一闪
/// （2026-10-20、10-22 两次验收：第一次说话时确认框一闪而过）；真要你答的一直开着，晚这么一点看不出来。
const DRAWER_SETTLE: Duration = Duration::from_millis(150);
/// 画一帧以前最多先办几件：补发的一页再长也不至于一直不画。
const BATCH: usize = 512;
/// 收工前最多等展示的图多久（`wait_pictures`）。
const PICTURE_WAIT: Duration = Duration::from_secs(2);

/// 一次在 shell 里画：从连上到收工。
pub struct Session {
    pub config: Config,
    pub core: Core,
    pub(super) incoming: mpsc::Receiver<Incoming>,
    pub(super) reader: crate::reader::Reader,
    notifier: Notifier,
    pub(super) painter: Painter<Stdout>,
    /// 从 shell 的脚本里调的：收工时不亮光标，脚本画提示符时亮（亮早了光标停在最后一行的末尾闪一下，2026-10-21 项目主人：
    /// 「光标会闪到那一行的最右边，很跳」）。直接在命令行里跑的照旧亮。
    pub hooked: bool,
    media: Media,
    /// 输入法跟着打字状态切（同全屏 `ime.rs`）：抽屉开着、没在写字时关成英文，写字、收起时开回来。
    ime: crate::ime::Ime,
    _raw: RawMode,
}

impl Session {
    /// 连核心（不进任何会话）、开原始模式、问终端颜色、开焦点报告、起读按键的线程。交回配色的起头（照问到的底色）。
    ///
    /// # Errors
    ///
    /// 读配置、开原始模式失败。
    pub fn start() -> io::Result<(Self, Look)> {
        let config = super::config()?;
        let (sender, incoming) = mpsc::channel();
        let to_core = sender.clone();
        let core = crate::core::spawn(
            config.layout.reconnect_ms,
            Start::Bare,
            Head::Shellhook,
            move |update| to_core.send(Incoming::Core(update)).is_ok(),
        );
        ratatui::crossterm::terminal::enable_raw_mode()?;
        let mut raw = RawMode { keyboard: false };
        let look = Look::new(terminal_colors());
        // kitty 键盘协议（同全屏 `main.rs`）：认得 Ctrl+回车（打断、插的话马上发，`turn/interject.rs`）。在开始读按键以前问，
        // 回话不让读按键读走；不认的终端不开。收工、出错时关（`RawMode`）。
        if ratatui::crossterm::terminal::supports_keyboard_enhancement().unwrap_or(false) {
            ratatui::crossterm::execute!(
                io::stdout(),
                PushKeyboardEnhancementFlags(KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES)
            )?;
            raw.keyboard = true;
        }
        // 被 `kill`、`timeout` 结束时照样还原上面开的，再照信号结束（`quit_signals.rs`，2026-11-28 审计第 4 条）。
        let keyboard = raw.keyboard;
        crate::quit_signals::install(
            None,
            Box::new(move |out| crate::modes::restore_line(out, keyboard)),
        );
        // 终端在不在前台：不在时回答好了、在等你确认弹通知（同全屏「系统通知」，2026-10-20 项目主人验收要的）。
        ratatui::crossterm::execute!(io::stdout(), EnableFocusChange)?;
        // 括号粘贴（同全屏）：粘进来的多行字是一次粘贴，中间的回车不当插话（2026-11-25 查出原来没开，多行粘贴在任何终端上
        // 都拆成几次插话）。收工、出错时关（`RawMode`）；shell 读下一行以前自己会再开。
        ratatui::crossterm::execute!(io::stdout(), EnableBracketedPaste)?;
        let reader = crate::reader::Reader::spawn(move |read| match read {
            crate::reader::Read::Event(event) => sender.send(Incoming::Key(event)).is_ok(),
            // 终端往输入里回的话（`reader/replies.rs`）：shell 里用不上，不当按键。
            crate::reader::Read::Reply(_) => true,
        });
        core.send(Command::FetchHuman(config.language.code().to_string()));
        let depth = crate::theme::Depth::detect(|name| std::env::var(name).ok());
        let ime = crate::ime::Ime::start(&config.layout.ime, |name| std::env::var(name).ok());
        let session = Self {
            ime,
            notifier: notifier(&config),
            media: Media::new(&config),
            config,
            core,
            incoming,
            reader,
            painter: Painter::new(io::stdout(), depth),
            hooked: false,
            _raw: raw,
        };
        Ok((session, look))
    }

    /// 画这一轮，到它结束（或者按了 Ctrl+C 不等了）；`banner` 是这一轮前面先印的几行（换了会话的那一行）。
    ///
    /// # Errors
    ///
    /// 写终端失败。
    pub fn drive(
        &mut self,
        turn: &mut Turn,
        banner: impl Fn(&Turn) -> Option<Line<'static>>,
    ) -> io::Result<()> {
        let started = Instant::now();
        let spinner = self.config.timeline.spinner_ms.max(16);
        let mut drawer_seen: Option<String> = None;
        // 开着的抽屉是哪个、什么时候开的。
        let mut opened: Option<(String, Instant)> = None;
        let mut bannered = false;
        let mut lingered: Option<Instant> = None;
        // 抽屉里写字时停住的上面那段正文。
        let mut frozen: Option<Vec<String>> = None;
        // 已经印进终端滚动历史的前几行（[`View::lines_held`] 排出来的那些里的前几行）：不再画、收工时不再印。
        let mut committed = 0;
        // 先不露光标（2026-10-20 验收）：活动区原地刷新时光标跟着跳；留出输入那一行以后亮在那一行（`paint.rs` 的 `Caret`），
        // 收工时还回来。
        ratatui::crossterm::execute!(io::stdout(), ratatui::crossterm::cursor::Hide)?;
        while !turn.done {
            // 这一轮结束了、有任务在这一轮里结束：核心要叫醒她的，同一刻就开下一轮；等过这么久没开的就是不叫了。
            match (turn.lingering, lingered) {
                (true, None) => lingered = Some(Instant::now()),
                (true, Some(since)) if since.elapsed() >= LINGER => break,
                (false, _) => lingered = None,
                _ => {}
            }
            // 等到一件，再把已经到了的都办完才画：接上会话补发的那一页一件一件来，每件画一帧的话，以前弹过、已经答了的
            // 确认框会闪一下（2026-10-20 项目主人验收）。
            let first = match self.incoming.recv_timeout(Duration::from_millis(spinner)) {
                Ok(first) => Some(first),
                Err(mpsc::RecvTimeoutError::Timeout) => None,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            };
            let rest: Vec<Incoming> = self.incoming.try_iter().take(BATCH).collect();
            if first
                .into_iter()
                .chain(rest)
                .any(|incoming| self.take(turn, incoming))
            {
                break;
            }
            super::dreaming::tick(turn, &self.config);
            turn.climb(&self.config);
            turn.look.apply(&self.config);
            let (width, height) = size();
            let frame =
                usize::try_from(started.elapsed().as_millis() / u128::from(spinner)).unwrap_or(0);
            let view = self.view(turn, width, height, frame);
            // 不印运行状态行（词、用时）：shell 里只要转圈（2026-10-20 项目主人验收：不要文字进度条）。
            let (mut lines, held) = view.lines_held(&turn.transcript, turn.scope(), true);
            // 排的时候记下要读的图（展示的图，`picture.rs`），发给核心；链接卡片 shell 里不画，不要。
            for blob in self.media.cards.borrow_mut().take().1 {
                self.core.send(Command::FetchBlob(blob));
            }
            if let Some(dream) = &turn.dream {
                lines.extend(
                    view.dream_lines(&turn.transcript, dream)
                        .into_iter()
                        .map(Printed::from),
                );
            }
            // 开着的抽屉画在最下面，最多占一半高（图纸「确认和提问」）；开着满 `DRAWER_SETTLE` 才画。
            let current = turn.asking.current();
            let call = current.as_ref().map(|(call, _)| call.clone());
            if opened.as_ref().map(|(c, _)| c) != call.as_ref() {
                opened = call.map(|c| (c, Instant::now()));
            }
            let settled_open = opened
                .as_ref()
                .is_some_and(|(_, at)| at.elapsed() >= DRAWER_SETTLE);
            let drawer = if settled_open {
                turn.asking
                    .height(&self.config, width, height / 2)
                    .unwrap_or(0)
            } else {
                0
            };
            // 排着的插话、提前敲的那一行接在最下面（`typing.rs`）；抽屉开着时按键归抽屉，不画敲的那一行。
            let (typing, typed_col) =
                super::typing::lines(turn, &self.config, width, !settled_open);
            lines.extend(typing.into_iter().map(Printed::from));
            // 活动区最多占终端高减一行（「怎么印」第 2 条）。
            let room = usize::from(height.saturating_sub(1 + drawer)).max(1);
            // 抽屉里写字的那一格（抽屉里第几行、第几列）：光标停在那里，输入法的候选框跟着它。
            let mut caret = None;
            let mut box_lines = Vec::new();
            if drawer > 0 {
                let (asking, config) = (&mut turn.asking, &self.config);
                box_lines = self.painter.render(width, drawer, |frame| {
                    caret = asking.draw(frame, frame.area(), config);
                })?;
            }
            // 滚出去的、定下来了的先印进终端的滚动历史，往上翻得到（「怎么印」第 2 条，2026-10-26 项目主人：「正文输出也会
            // 被限制在滚动区域里。全部输出完之后才会完整显示出来」）；还会变的（没收好的时间线、末尾转着的）留在活动区。抽屉里
            // 写字时正文停住，不印。
            let mut scrolled = Vec::new();
            if caret.is_none() {
                let over = lines.len().saturating_sub(committed + room);
                let more = over.min(held.saturating_sub(committed));
                if more > 0 {
                    let going = &lines[committed..committed + more];
                    scrolled = self.painter.printed(width, going)?;
                    self.media.pictures.borrow().settle(going, &mut scrolled);
                    committed += more;
                }
            }
            // 活动区里还不印图：记号那一行写「[图片] 标题」（`picture.rs`）。
            let rest = &self
                .media
                .pictures
                .borrow()
                .live(&lines[committed.min(lines.len())..]);
            let tail = rest.len().saturating_sub(room);
            // 还是长过的：最上面那一行留空，和提示符那一行隔开，同没长过时开头空的那一行（2026-10-26 项目主人看截图：
            // 「这里如果能留一个空行就更好了」，原来那一行跟着截掉了，正文贴着提示符）。印进历史以后提示符已经滚上去了，不留。
            let fresh = if tail > 0 && room > 1 && committed == 0 {
                let mut shown = vec![Printed::default()];
                shown.extend_from_slice(&rest[tail + 1..]);
                self.painter.printed(width, &shown)?
            } else {
                self.painter.printed(width, &rest[tail..])?
            };
            // 写字时上面的正文停住（计时、转圈不再走）：不然每一拍都重画，光标回上面再跳回来（2026-10-22 验收）。
            let mut live = match (caret, &mut frozen) {
                (Some(_), Some(kept)) => kept.clone(),
                (Some(_), slot) => slot.insert(fresh).clone(),
                (None, slot) => {
                    *slot = None;
                    fresh
                }
            };
            let above = live.len();
            live.extend(box_lines);
            let caret = caret
                .map(|(x, y)| (above + usize::from(y), x))
                .or_else(|| typed_col.map(|(below, col)| (above.saturating_sub(1 + below), col)));
            let mut settled = match banner(turn).filter(|_| !bannered) {
                Some(line) => {
                    bannered = true;
                    self.painter.lines(width, &[Line::default(), line])?
                }
                None => Vec::new(),
            };
            settled.extend(scrolled);
            self.painter.frame_at(&settled, &live, caret)?;
            // 新开了一个抽屉：弹「在等你确认」「在等你回答」。
            let current = current.filter(|_| settled_open);
            if let Some((call, question)) = &current
                && drawer_seen.as_ref() != Some(call)
            {
                self.notifier
                    .about(turn.transcript.title.clone(), turn.look.notify_who());
                self.notifier.tell(if *question {
                    notify::Event::Asking
                } else {
                    notify::Event::Approving
                });
            }
            drawer_seen = current.map(|(call, _)| call);
            // 确认、提问的抽屉开着、没在写补充、其他答案、理由时按键是 y、n、j、k 这些：输入法关成英文（同全屏
            // `app` 的 `tick`，2026-10-22 项目主人：「tui 某些时候会加 fcitx5 处理，你加了吗」）。
            self.ime.typing(!settled_open || turn.asking.editing());
            self.send_out()?;
        }
        self.wait_pictures(turn);
        turn.settle_clips(&self.incoming, &mut self.config, &self.core);
        // 收工以前读按键的线程已经读走、还没处理的字也收下：先让它停下，再把排着的拿完（实测：答得快时最后几个字会丢）。
        self.reader.pause();
        for event in self.incoming.try_iter() {
            if let Incoming::Key(event) = event {
                turn.keep_typed(&event, &self.config);
            }
        }
        self.reader.resume();
        // 定下来：整段照最后的样子印一遍（做完收起的照配置收起），留在滚动区。
        let (width, height) = size();
        let view = self.view(turn, width, height, 0);
        let mut lines = view.lines(&turn.transcript, turn.scope(), turn.todos_changed);
        // 末尾信息行和下一个提示符之间空一行（2026-12-06 主人）：只在定稿这一遍加，活动区不加（擦写时会多一行）。
        if !lines.is_empty() {
            lines.push(Printed::default());
        }
        let rest = &lines[committed.min(lines.len())..];
        let mut settled = self.painter.printed(width, rest)?;
        self.media.pictures.borrow().settle(rest, &mut settled);
        self.painter.finish()?;
        self.painter.frame(&settled, &[])?;
        if !self.hooked {
            ratatui::crossterm::execute!(io::stdout(), ratatui::crossterm::cursor::Show)?;
        }
        self.notifier
            .about(turn.transcript.title.clone(), turn.look.notify_who());
        match turn.ended {
            Some(EndReason::Completed) => self.notifier.tell(notify::Event::Replied),
            Some(EndReason::Error) => self.notifier.tell(notify::Event::Failed),
            _ => {}
        }
        self.send_out()
    }

    /// 办一件：核心来的交给这一轮，按键先看焦点再交给这一轮。交回 `true` 是不等了（按了两下 Ctrl+C）。
    fn take(&mut self, turn: &mut Turn, incoming: Incoming) -> bool {
        match incoming {
            // 展示的图读回来了（`picture.rs`，排期第 33 条）：记进账，下一帧排的时候画。
            Incoming::Core(Update::BlobSaved { blob, path }) => {
                self.media.cards.borrow_mut().saved(blob, path);
                false
            }
            Incoming::Core(update) => {
                turn.core(update, &mut self.config, &self.core);
                false
            }
            Incoming::Key(event) => {
                // 输入法也要知道：去了后台的不切（2026-10-26 项目主人：「在非聚焦的情况下弹确认框之类的东西，也会导致
                // fcitx5 切换输入状态」，原来只告诉了通知）。
                match event {
                    Event::FocusGained => {
                        self.notifier.focus(true);
                        self.ime.focus(true);
                    }
                    Event::FocusLost => {
                        self.notifier.focus(false);
                        self.ime.focus(false);
                    }
                    _ => {}
                }
                turn.key(&event, &self.core, &self.config)
            }
        }
    }

    /// 展示的图还在路上的（回答得快，这一轮先结束了）：最多等 [`PICTURE_WAIT`] 再印最后那一段，不然只印出标题（`picture.rs`）。
    /// 等的时候敲的字照旧留着，核心别的推送照常交给这一轮。
    fn wait_pictures(&mut self, turn: &mut Turn) {
        // 先照最后的样子排一遍：这一轮在主循环排到那张图以前就结束了的，要的图这时才记上。
        let (width, height) = size();
        drop(
            self.view(turn, width, height, 0)
                .lines(&turn.transcript, turn.scope(), false),
        );
        for blob in self.media.cards.borrow_mut().take().1 {
            self.core.send(Command::FetchBlob(blob));
        }
        let until = Instant::now() + PICTURE_WAIT;
        while self.media.cards.borrow().waiting_blobs() {
            let left = until.saturating_duration_since(Instant::now());
            match self.incoming.recv_timeout(left) {
                Ok(Incoming::Core(Update::BlobSaved { blob, path })) => {
                    self.media.cards.borrow_mut().saved(blob, path);
                }
                Ok(Incoming::Core(update)) => turn.core(update, &mut self.config, &self.core),
                Ok(Incoming::Key(event)) => turn.keep_typed(&event, &self.config),
                Err(_) => break,
            }
        }
    }

    /// 等配色那几项读回来（最多半秒），照它挑好：只印定下来的几行时没有主循环替它等。
    pub fn style(&mut self, turn: &mut Turn) {
        let until = Instant::now() + Duration::from_millis(500);
        while !turn.look.ready() {
            let left = until.saturating_duration_since(Instant::now());
            match self.incoming.recv_timeout(left) {
                Ok(Incoming::Core(update)) => turn.core(update, &mut self.config, &self.core),
                Ok(Incoming::Key(_)) => {}
                Err(_) => break,
            }
        }
        turn.look.apply(&self.config);
    }

    /// 印一行定下来的（前面空一行）。
    ///
    /// # Errors
    ///
    /// 写终端失败。
    pub fn note(&mut self, line: Line<'static>) -> io::Result<()> {
        let width = size().0;
        let settled = self.painter.lines(width, &[Line::default(), line])?;
        self.painter.frame(&settled, &[])
    }

    /// 几行定下来的直接印（后台命令结束的那几行）。
    ///
    /// # Errors
    ///
    /// 写终端失败。
    pub fn print(&mut self, turn: &Turn) -> io::Result<()> {
        let (width, height) = size();
        let view = self.view(turn, width, height, 0);
        let lines = view.lines(&turn.transcript, Scope::All, false);
        let settled = self.painter.printed(width, &lines)?;
        self.painter.frame(&settled, &[])
    }

    /// 收工：关焦点报告；原始模式在丢掉时关。
    ///
    /// # Errors
    ///
    /// 写终端失败。
    pub fn finish(self) -> io::Result<()> {
        // 关掉过的输入法开回来，等它切完。
        self.ime.finish();
        ratatui::crossterm::execute!(io::stdout(), DisableFocusChange)
    }

    pub(super) fn view<'a>(
        &'a self,
        turn: &'a Turn,
        width: u16,
        height: u16,
        frame: usize,
    ) -> View<'a> {
        View {
            config: &self.config,
            human: &turn.human,
            media: &self.media,
            board: &turn.board,
            width,
            height,
            frame,
            speaker: turn.speaker(),
        }
    }

    /// 攒着的通知（OSC 序列）写给终端。
    fn send_out(&mut self) -> io::Result<()> {
        let mut out = io::stdout();
        for sequence in self.notifier.outbox() {
            out.write_all(sequence.as_bytes())?;
        }
        out.flush()
    }
}

/// 终端多宽多高，问不到的照 80×24。
pub(super) fn size() -> (u16, u16) {
    ratatui::crossterm::terminal::size().unwrap_or((80, 24))
}

/// 问终端的字色、底色和 16 色（在开始读按键以前问，回话不让读按键读走），装上，交回底色深不深（明暗自动照它）。
fn terminal_colors() -> Option<bool> {
    let ground = crate::theme::terminal_colors::probe_ground();
    let colors = crate::theme::terminal_colors::probe();
    let depth = crate::theme::Depth::detect(|name| std::env::var(name).ok());
    crate::theme::terminal_colors::install(colors, ground, depth);
    ground.map(|g| g.dark)
}

/// 系统通知：照全屏的做法，提示音放在同一个缓存目录。
fn notifier(config: &Config) -> Notifier {
    let cache = miyu_client::places::cache_root(&miyu_client::places::Env::current()).ok();
    let sounds = cache.map(|root| root.join("tui").join("sounds"));
    Notifier::new(
        config.notify.clone(),
        config.text.notify.clone(),
        |name| std::env::var(name).ok(),
        sounds,
    )
}

/// 原始模式、键盘协议、括号粘贴：收工、出错都关上，不把 shell 留在原始模式里。
struct RawMode {
    /// 开了 kitty 键盘协议。
    keyboard: bool,
}

impl Drop for RawMode {
    fn drop(&mut self) {
        if self.keyboard {
            // 关不掉也没处报：在收尾里。
            drop(ratatui::crossterm::execute!(
                io::stdout(),
                PopKeyboardEnhancementFlags
            ));
        }
        drop(ratatui::crossterm::execute!(
            io::stdout(),
            DisableBracketedPaste
        ));
        if ratatui::crossterm::terminal::disable_raw_mode().is_err() {}
    }
}
