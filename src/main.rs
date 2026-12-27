//! 终端界面的演示程序：全屏，底下一个圆角输入框，连上重制版的核心跟她说话。
//!
//! 设计见仓库的 `internal/designs/13-终端界面.md`；连核心的走法照 `miyu ask`（`internal/blueprint/cli/ask.md`）。

mod app;
mod ascii;
mod avatars;
mod backstage;
mod body_view;
mod caret;
mod cells;
mod changes;
mod clipboard;
mod commands;
mod config;
mod core;
mod crash;
mod diagrams;
mod diff;
mod drawer;
mod dream;
mod editor;
mod features;
mod figures;
mod focus;
mod frame_log;
mod frame_output;
mod from_json;
mod fuzzy;
mod glyph_guard;
mod history;
mod human;
mod ime;
mod incoming;
mod input;
mod jobs;
mod language;
mod launch;
mod linebreak;
mod link_cards;
mod list_search;
mod local;
mod markdown;
mod mascot;
mod mention;
mod menu;
mod meter;
mod model_list;
mod modes;
mod money;
mod note;
mod notify;
mod oobe;
mod open;
mod pacing;
mod pairs;
mod pick_box;
mod pixel_mouse;
mod pointer;
mod pools;
mod preedit;
mod probe;
mod pulse;
mod quit_signals;
mod reader;
mod rng;
mod scratch;
mod screen;
mod scrollbar;
mod service;
mod session_list;
mod settings;
mod sheet;
mod shellhook;
mod shown_files;
mod side_select;
mod skill_word;
mod startup;
mod tabs;
mod theme;
mod tips;
mod transcript;
mod trim;
mod ui;
mod usage;
mod view_stream;
mod voice;
mod widgets;
mod zone;

use std::io::{self, Write, stdout};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use ratatui::crossterm::{cursor, execute, terminal};

use miyu_client::places::Env;

use app::App;
use config::Config;
use incoming::{Incoming, dispatch};

/// 全屏终端：活跃时逐格比、闲了放掉缓冲（screen）；输出由 frame_output 暂存到准备完成。
type Screen = screen::Screen<ratatui::backend::CrosstermBackend<frame_output::Output<io::Stdout>>>;

fn main() -> io::Result<std::process::ExitCode> {
    // `miyu shellhook …`：核心转交成 `miyu-tui shellhook …`，不进全屏（图纸 `shellhook.md`）。
    let mut args = std::env::args().skip(1).peekable();
    if args.peek().is_some_and(|first| first == "shellhook") {
        return Ok(notify::settled(shellhook::main(args.skip(1).collect())));
    }
    match startup::parse() {
        Ok(launch) => {
            let done = fullscreen(launch);
            // 是收到要结束的信号退的：收拾完了照那个信号结束（`quit_signals.rs`），不等通知。
            quit_signals::end();
            notify::settled(done).map(|()| std::process::ExitCode::SUCCESS)
        }
        Err(code) => Ok(code),
    }
}

/// 全屏的终端界面。
fn fullscreen(launch: startup::Launch) -> io::Result<()> {
    // 堆的两个参数（glibc 上限 arena、定大块门槛）：还没起别的线程时定（蓝图「量尺」图片内存，2026-10-16 量过：23 张图画过
    // 以后 54 MiB，定了以后 23 MiB；解码大图的十几 MB 放掉以后留在 glibc 手里、还不回去）。别的平台什么都不做。
    miyu_client::heap::tune();
    if startup::early(&launch) {
        return Ok(());
    }
    // 配置先读：读不懂就别进全屏，错误照原样打在终端里。界面语言照系统语言（蓝图「界面语言」）。
    let table = language::LanguageTable::builtin().map_err(io::Error::other)?;
    let language = table.detect(|name| std::env::var(name).ok());
    // 启动时是自动：照系统语言（蓝图「界面语言」）。
    let config = Config::load(&language, true).map_err(io::Error::other)?;
    // 连核心的线程最先起（核心没在跑的当场拉起），和下面进全屏、问终端的几样并着走；核心那头推来的先在通道里排着，
    // 主循环起来再收（蓝图「连核心」第 1 条，2026-10-15 核心拆冷启动：原来问完终端才拉起核心，晚了约 6 毫秒）。
    let (sender, incoming) = mpsc::channel();
    let to_core = sender.clone();
    let core = core::spawn(
        config.layout.reconnect_ms,
        launch.start.clone(),
        core::Head::Tui,
        move |update| to_core.send(Incoming::Core(update)).is_ok(),
    );
    // 初始化原始模式、备用屏及 panic 收尾；自定义 writer 用来收齐一帧。
    drop(ratatui::init());
    // 进了全屏先藏光标：画第一帧以前要问终端好几样（键盘协议、能不能显示图、配色），这时光标露在左上角，第一帧才藏起来、
    // 挪到框里（2026-10-22 项目主人：「光标是从左上角移动到输入框」）。
    execute!(stdout(), cursor::Hide).inspect_err(|_| ratatui::restore())?;
    let mut terminal = screen().inspect_err(|_| ratatui::restore())?;
    let keyboard = match modes::enter() {
        Ok(keyboard) => keyboard,
        Err(e) => {
            ratatui::restore();
            return Err(e);
        }
    };
    // ratatui::init 装的崩溃处理只收拾原始模式和备用屏；鼠标、粘贴、键盘协议也要收，
    // 不然崩了以后终端里一动鼠标就是一串乱码。
    let previous = std::panic::take_hook();
    let saved = config.text.crash_saved.clone();
    std::panic::set_hook(Box::new(move |info| {
        // 已经在崩了，收拾失败也只能说一声，接着把崩溃信息交给原来的处理。
        if let Err(e) = modes::leave(keyboard) {
            eprintln!("终端没收拾干净：{e}");
        }
        previous(info);
        // 调用栈记进文件，下一次复现不出来的也留得下位置（蓝图「崩了」）。
        if let Some(path) = crash::record(info) {
            eprintln!("{}", saved.replace("{path}", &path.display().to_string()));
        }
    }));
    // 收到要结束的信号（`kill`、`pkill`、`timeout`）：叫主循环照常退，到点没退完的当场还原终端（`quit_signals.rs`）。
    let to_quit = sender.clone();
    quit_signals::install(
        Some(Box::new(move || to_quit.send(Incoming::Quit).is_ok())),
        Box::new(move |out| modes::restore_now(out, keyboard)),
    );
    // 问终端能不能显示图：进了全屏、还没开始读按键的时候问（蓝图「图片、公式和 mermaid 图」第 1 条）。
    let graphics = figures::terminal::probe();
    // 问终端的字色、底色：明暗「自动」照它挑深浅（蓝图「主题」第 3 条），终端配色照它推底色；同样在开始读按键之前问。
    let ground = theme::terminal_colors::probe_ground();
    // 问终端调色板 16 色的真颜色：终端配色的流光照它算渐变、底色照它推（蓝图「主题」第 10 条），同样在开始读按键之前问。
    let colors = theme::terminal_colors::probe();
    let result = run(
        &mut terminal,
        (config, core, (sender, incoming)),
        (graphics, ground, colors),
        keyboard,
        launch,
    );
    modes::leave(keyboard)?;
    ratatui::restore();
    // 起来时藏了光标（上面 `cursor::Hide`）：最后一帧没在显示光标的，退出以后 shell 里也看不见，这里明着亮回来（2026-11-28
    // 审计第 4 条的测试照出来的：收到信号叫主循环退的也走这一条）。
    execute!(stdout(), cursor::Show)?;
    result
}

/// 换一块新画布；帧外的输出不暂存。
fn screen() -> io::Result<Screen> {
    Ok(screen::Screen::new(
        ratatui::backend::CrosstermBackend::new(frame_output::Output::new(stdout())),
    ))
}

/// 主循环：画一帧，等事件；一次把攒着的都处理完再画，空闲时不重画。
///
/// 终端的事件在一个线程里读，核心在另一个线程里连，都送进同一个通道，主循环只等这一个口子。
fn run(
    terminal: &mut Screen,
    (config, core, (sender, incoming)): (
        Box<Config>,
        core::Core,
        (mpsc::Sender<Incoming>, mpsc::Receiver<Incoming>),
    ),
    (graphics, ground, colors): (
        Option<figures::Graphics>,
        Option<theme::terminal_colors::Ground>,
        Option<theme::terminal_colors::Colors>,
    ),
    keyboard: bool,
    launch: startup::Launch,
) -> io::Result<()> {
    let to_main = sender.clone();
    let to_wake = sender.clone();
    // 点开看的 mermaid 大图放在机器共用的缓存目录下（蓝图「图片、公式和 mermaid 图」第 4 条）。
    let zoom_dir = miyu_client::places::cache_root(&Env::current())
        .ok()
        .map(|root| root.join("tui").join("diagrams"));
    // 一格几个像素：拖滚动条按像素报鼠标时换回格子用（`pixel_mouse.rs`）。
    let cell = graphics.as_ref().map(|g| {
        let c = g.cell();
        (c.width, c.height)
    });
    let figures = figures::Figures::start(graphics, &config.figures, zoom_dir, move |done| {
        to_main.send(Incoming::Figure(done)).is_ok()
    });
    // 读按键的线程：让出终端给编辑器时停下（`reader.rs`）。
    let reader = reader::Reader::spawn(move |read| {
        let incoming = match read {
            reader::Read::Event(event) => Incoming::Terminal(event),
            reader::Read::Reply(text) => Incoming::Reply(text),
        };
        sender.send(incoming).is_ok()
    });
    let human = human::Human::default();
    // 放在堆上：整个程序的状态二十来 KB，主循环一直开着，摸过的栈页一直算在终端头上（蓝图「量尺」的栈）。
    let mut app = Box::new(App::new(config, core, human, figures));
    app.screen.pixel.cell = cell;
    // 跟随壁纸盯着的文件变了：叫醒主循环，这一拍再找（蓝图「主题」的「跟随壁纸」第 3 条）。
    // 头像的主色、壁纸在后台取好了：同样叫醒主循环，不每一拍醒来看（蓝图「空闲不醒」）。
    let wake: theme::wallpaper::Wake =
        std::sync::Arc::new(move || if to_wake.send(Incoming::Wake).is_err() {});
    app.screen.wallpaper.set_wake(wake.clone());
    app.screen.seeds.set_wake(wake.clone());
    app.link.service.set_wake(wake.clone());
    app.link.backstage.set_wake(wake.clone());
    app.link.opener.set_wake(wake.clone());
    // 画帧要知道的文件在不在、改没改：在后台问，问回来变了叫醒重画（审计第一批第 7 条，`probe.rs`）。
    probe::run_in_background(wake.clone());
    // 系统通知点了（`notify-send` 在另一个线程里等着）：叫醒主循环切过去（「系统通知」第 8 条）。
    app.notifier.set_wake(wake);
    // 终端显示得了几种颜色，启动时看一次（蓝图「主题」第 8 条）；问到的终端颜色在挑主题以前装上（终端配色照它推底色）。
    let depth = theme::Depth::detect(|name| std::env::var(name).ok());
    theme::terminal_colors::install(colors, ground, depth);
    app.set_terminal_dark(ground.map(|g| g.dark));
    // `--resume` 进已有的会话：连上以前不开人格、预设框（`app/start_entered.rs`）。
    app.boxes.entering = matches!(launch.start, core::Start::Resume(_));
    // 先画后连：照上次记下的样子摆好，第一帧不等核心（蓝图「连核心」第 1 条，`app/look.rs`）。
    app.restore_look();
    // `MIYU_TUI_MASCOT`：照本机的模型文件画吉祥物（蓝图「吉祥物包」第 5 条）。
    app.mascot_preview();
    // `--page config`：一起来就停在配置页（蓝图「配置页」第 1 条）。
    if launch.page == Some("config") {
        app.open_settings(true);
    }
    // `--page oobe`：不看标记，重走一遍第一次打开的引导（蓝图「第一次打开的引导」第 3 条）。
    if launch.page == Some("oobe") {
        app.open_oobe();
    }
    let mut pointer = pointer::Pointer::default();
    // 量性能用：给了路径才记每一帧的耗时（蓝图「环境变量」）。
    let log_path = std::env::var_os("MIYU_TUI_FRAME_LOG").map(std::path::PathBuf::from);
    let slow = Duration::from_millis(app.config.layout.slow_frame_ms);
    let mut log = frame_log::FrameLog::open(log_path.as_deref(), slow);
    // 画完过一阵没再画：放掉画面的缓冲，只留指纹（蓝图「每一帧」）。
    let mut parking = screen::idle::Parking::new(app.config.layout.screen_park_ms);
    // macOS「终端」把输入法预编辑插进光标那一行、挤坏那一行：按了键以后整行重写（`preedit.rs`）。
    let squeezes = preedit::squeezes(|name| std::env::var(name).ok());
    while !app.quit {
        app.tell_main_session();
        frame(terminal, &mut app, &mut pointer, depth, &mut log)?;
        let drawn_at = Instant::now();
        parking.drawn(drawn_at);
        // 这一帧整屏空着在等 `ui.welcomed`：问到了当场画首页，不等下一拍（蓝图「每一帧」；2026-10-15 冷启动查出，空着的
        // 那一帧画在连上之前，首页要等它后面的一拍，白等三十毫秒）。
        let waiting = app.seen().welcome_pending(drawn_at);
        let arrived = |app: &App| waiting && !app.seen().welcome_pending(Instant::now());
        let Ok(mut next) = parking.wait(terminal, app.deadline(), |w| incoming.recv_timeout(w))
        else {
            break;
        };
        let mut urgent = false;
        let mut typed = false;
        while let Some(message) = next {
            typed |= matches!(&message, Incoming::Terminal(e) if pacing::urgent(e));
            urgent |= typed;
            note_resize(terminal, &message);
            dispatch(&mut app, message);
            urgent |= arrived(&app) || std::mem::take(&mut app.screen.draw_now);
            next = incoming.try_recv().ok();
        }
        // 离上一帧还不到 `frame_ms`：接着收，到点一起画（蓝图「每一帧」：一段段推来的字每段画一帧，
        // 一秒上百帧，输入法的预编辑跟着光标重画，打字时狂闪）。按了键、粘贴的不等这一拍，只再等
        // `key_burst_ms` 把一串一起到的收齐就画。
        let beat = Duration::from_millis(app.config.layout.frame_ms);
        let burst = Duration::from_millis(app.config.layout.key_burst_ms);
        let mut until = pacing::deadline(drawn_at, beat, Instant::now(), burst, urgent);
        while let Some(left) = until
            .checked_duration_since(Instant::now())
            .filter(|d| !d.is_zero())
        {
            match incoming.recv_timeout(left) {
                Ok(message) => {
                    let key = matches!(&message, Incoming::Terminal(e) if pacing::urgent(e));
                    typed |= key;
                    note_resize(terminal, &message);
                    dispatch(&mut app, message);
                    if key || arrived(&app) || std::mem::take(&mut app.screen.draw_now) {
                        until = pacing::deadline(drawn_at, beat, Instant::now(), burst, true)
                            .min(until);
                    }
                }
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return Ok(()),
            }
        }
        app.tick();
        if squeezes && typed {
            terminal.rewrite_rows(preedit::rows(app.screen.areas.frame, app.screen.caret.at));
        }
        // 拿回焦点、主题跟着终端的颜色：再问一次终端的颜色（蓝图「主题」第 11 条）。
        if std::mem::take(&mut app.screen.ask_colors) {
            app.ask_colors_again(&reader)?;
        }
        // `/images off`：贴上去的图删掉、整屏重画（蓝图「图片、公式和 mermaid 图」第 10 条）。
        if std::mem::take(&mut app.screen.wipe) {
            wipe(terminal)?;
            pointer = pointer::Pointer::default();
        }
        if std::mem::take(&mut app.suspend) {
            suspend(terminal, keyboard)?;
            app.terminal_back();
            app.media.figures.borrow_mut().forget();
            pointer = pointer::Pointer::default();
        }
        // 点了本机的文本文件：让出终端给编辑器，退出了再回来（蓝图「她的回答：Markdown」第 10 条）。
        if let Some((editor, file)) = app.typing.edit.take() {
            let edited = edit(terminal, keyboard, &reader, &editor, &file);
            app.terminal_back();
            app.edited(edited);
            pointer = pointer::Pointer::default();
        }
    }
    app.finish();
    Ok(())
}

/// 终端报了换大小：画面下一帧重新量（`Screen::resized`；别的时候照上一帧的大小画，不再每帧量）。
fn note_resize(screen: &mut Screen, message: &Incoming) {
    if matches!(
        message,
        Incoming::Terminal(ratatui::crossterm::event::Event::Resize(..))
    ) {
        screen.resized();
    }
}

/// Ctrl+Z：还原终端、挂起自己；`fg` 回来以后重新进全屏，下一帧整屏重画（蓝图 `tui.md`「按键」）。
/// 只停自己：核心在自己的进程组里，照常在后台跑。
#[cfg(unix)]
fn suspend(screen: &mut Screen, keyboard: bool) -> io::Result<()> {
    modes::leave(keyboard)?;
    ratatui::restore();
    // 挂起期间回到 shell：光标要看得见（同退出时）。
    execute!(stdout(), cursor::Show)?;
    rustix::process::kill_process(rustix::process::getpid(), rustix::process::Signal::TSTP)?;
    // 到这里已经 `fg` 回来了。
    reenter(screen, keyboard)
}

/// 回全屏：不能调 ratatui 的 `clear`、不能重新探测键盘协议：它们都要读终端的回话，而读按键的线程一直占着读的锁，
/// 读不到就超时报错。所以自己清屏、换一块新画布（下一帧整屏重画），键盘协议照启动时探到的开回去。
fn reenter(screen: &mut Screen, keyboard: bool) -> io::Result<()> {
    terminal::enable_raw_mode()?;
    execute!(
        stdout(),
        terminal::EnterAlternateScreen,
        terminal::Clear(terminal::ClearType::All)
    )?;
    modes::on(keyboard)?;
    *screen = self::screen()?;
    Ok(())
}

/// 整屏擦一遍：kitty 的图全删掉（认不得的终端这一句可能印成字，紧接着就清屏了），清屏，下一帧整屏重画。
fn wipe(screen: &mut Screen) -> io::Result<()> {
    use std::io::Write;
    let mut out = stdout();
    out.write_all(b"\x1b_Ga=d,d=A,q=2\x1b\\")?;
    out.flush()?;
    screen.clear()
}

/// 让出终端给编辑器：关掉鼠标、粘贴、键盘协议和原始模式，读按键的停下；编辑器退出了回全屏（它自己离开了备用屏的
/// 马上进回去）、接着读（蓝图「她的回答：Markdown」第 10 条）。
/// 核心在别的线程，推来的攒在通道里，回来再画。
fn edit(
    screen: &mut Screen,
    keyboard: bool,
    reader: &reader::Reader,
    editor: &str,
    file: &std::path::Path,
) -> io::Result<()> {
    reader.pause();
    modes::leave(keyboard)?;
    // 不离开备用屏：离开会露出底下 shell 的内容，光标先飞到左下角再飞进编辑器（2026-09-30 项目主人）。这一帧留着，
    // 光标藏起来，等编辑器自己画上来。
    execute!(stdout(), cursor::Hide)?;
    // 等编辑器时终端里按的 `Ctrl+C` 交给编辑器办，界面不退（同 `system(3)`，`quit_signals.rs`）。先让出、再回熟模式：
    // 回了熟模式 `Ctrl+C` 就是信号，反过来中间有一小段按了会把界面结束。
    let ran = quit_signals::yielded(|| {
        terminal::disable_raw_mode()?;
        editor::run(editor, file)
    });
    let back = reenter(screen, keyboard);
    reader.resume();
    ran.and(back)
}

#[cfg(not(unix))]
fn suspend(_screen: &mut Screen, _keyboard: bool) -> io::Result<()> {
    Ok(())
}

/// 画一帧，用同步输出包起来（蓝图 `tui.md`「每一帧」）：终端收齐了再画，传图的那一帧不会闪、光标不乱跳。
/// 不认的终端当没有。画失败了也要把结尾发出去，不然认得的终端会一直等。
/// 顺手照这一帧悬停的是不是链接，换鼠标指针的样子。画完、交给终端之前把宽字后面那格清空，再照色深统一换色
/// （蓝图「每一帧」、「主题」第 4、9 条）。
fn frame(
    terminal: &mut Screen,
    app: &mut App,
    pointer: &mut pointer::Pointer,
    depth: theme::Depth,
    log: &mut frame_log::FrameLog,
) -> io::Result<()> {
    let started = log.on().then(Instant::now);
    log.begin();
    let mut prep = Duration::ZERO;
    terminal.backend_mut().writer_mut().begin()?;
    // 只写变了的格子（闲了放掉过缓冲的，醒来这一帧照段写）；宽度认不准的字照 glyph_guard 送。
    let drawn = terminal.draw(|frame| {
        let at = started.map(|_| Instant::now());
        ui::draw(frame, app);
        ui::wide::tidy(frame.buffer_mut());
        theme::paint(frame.buffer_mut());
        theme::degrade(frame.buffer_mut(), depth);
        // 纯 ASCII 主题：剩下的符号换成 ASCII（check 13 ①）
        if sheet::read(|s| s.ascii) {
            ascii::frame(frame.buffer_mut());
        }
        prep = at.map_or(Duration::ZERO, |t| t.elapsed());
        // 光标交给画面那一层：这一帧要显示时由它挪过去、显示。别每帧先藏再显：kitty 的输入法预编辑挂在
        // 光标上，跟着藏/显，和输入框里的提示来回闪（2026-10-02 项目主人报的 fcitx5）。
        app.screen.caret.shown.then_some(app.screen.caret.at)
    });
    // 藏着的光标也挪到插入点：不留在这一帧最后写的格子（kitty 开了 `cursor_trail` 会拖尾）；显示着的
    // 那一下画面那一层已经挪过、显示过了。
    let drawn = drawn.and_then(|()| {
        let out = terminal.backend_mut().writer_mut();
        caret::park(app.screen.caret, out)?;
        app.screen.pixel.sync(out)?;
        pointer.set(app.pointing(), out)
    });
    // 画面、图片和光标都准备好了才送出；画失败了也带上同步结尾。
    terminal.backend_mut().writer_mut().finish()?;
    // 系统通知的转义序列（kitty 的 OSC 99、OSC 9）：画完一帧再写，一条一次写完，不被别的输出劈开（「系统通知」第 4 条）。
    let mut out = stdout();
    for sequence in app.notifier.outbox() {
        out.write_all(sequence.as_bytes())?;
    }
    out.flush()?;
    if let Some(started) = started {
        log.record(prep, started.elapsed());
    }
    drawn
}
