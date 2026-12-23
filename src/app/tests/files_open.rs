//! 「文件修改」那一页打开选中的文件、在文件夹里选中它（蓝图「文件修改」第 2a 条，OF-6）：按键、点路径要了什么，删到回收站的、
//! 不在了的不开，窄窗口里「Esc 返回」留到最后。单元测试里找不到任何程序（`launch::Env::current`），不会真的打开东西。

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{
    Event, KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::Rect;
use ratatui::style::Modifier;
use serde_json::json;

use super::files_page::{edit, press, screen};
use crate::app::App;
use crate::core::ToolStatus;
use crate::input::Draft;
use crate::launch::opener::{Outcome, What};
use crate::transcript::{Entry, Kind, Segment, Step, StepKind, ToolState};

/// 开着「文件修改」那一页，会话里有这几步。
fn page(steps: Vec<Step>) -> App {
    let (mut app, _sent) = crate::app::test_support::app();
    app.boxes.welcome_known = true;
    app.boxes.personas_known = true;
    app.talk.transcript.session = Some("s1".into());
    let mut entry = Entry::new(1, Kind::Steps, String::new());
    let mut segment = Segment::new();
    segment.steps = steps;
    segment.finished = true;
    entry.segment = Some(segment);
    app.talk.transcript.entries.push(entry);
    app.submit(Draft::plain("/files"));
    assert!(app.boxes.files_page.is_some());
    app
}

fn trash(path: &str) -> Step {
    let args = json!({"file_path": path});
    Step::new(StepKind::Tool {
        name: "trash".into(),
        args: args.to_string(),
        parsed: args,
        state: ToolState::Done(ToolStatus::Ok),
        output: String::new(),
        said: None,
    })
}

/// 一个真在的文件（临时目录里），用完就删。
struct Real(PathBuf);

impl Real {
    fn new(name: &str) -> Real {
        let dir = std::env::temp_dir().join(format!("miyu-files-open-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join(name);
        std::fs::write(&file, "x").unwrap();
        Real(file)
    }

    fn text(&self) -> String {
        self.0.display().to_string()
    }
}

impl Drop for Real {
    fn drop(&mut self) {
        drop(std::fs::remove_file(&self.0));
    }
}

fn notice(app: &App) -> Option<String> {
    app.typing.notice.as_ref().map(|n| n.text.clone())
}

/// 等后台做完、弹出提示。
fn said(app: &mut App) -> String {
    let end = Instant::now() + Duration::from_secs(5);
    loop {
        app.woken();
        if let Some(text) = notice(app) {
            return text;
        }
        assert!(Instant::now() < end, "等不到提示");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn mouse(app: &mut App, kind: MouseEventKind, (column, row): (u16, u16)) {
    app.handle(Event::Mouse(MouseEvent {
        kind,
        column,
        row,
        modifiers: KeyModifiers::NONE,
    }));
}

/// 画一帧，交回 `area` 里带下划线的有几格。
fn underlined(app: &mut App, area: Rect) -> usize {
    let mut term = Terminal::new(TestBackend::new(140, 24)).unwrap();
    term.draw(|f| crate::ui::draw(f, app)).unwrap();
    let buffer = term.backend().buffer();
    area.positions()
        .filter(|&p| buffer[p].modifier.contains(Modifier::UNDERLINED))
        .count()
}

#[test]
fn o_opens_the_file_and_d_selects_it_and_with_ctrl_neither() {
    let mut app = page(vec![edit("src/甲.rs", "c1", "a\n", "b\n")]);
    app.talk.transcript.workspace = Some(std::env::temp_dir().display().to_string());
    // 相对的路径照会话的工作区认，不照界面自己的工作目录。
    let file = std::path::absolute(std::env::temp_dir().join("src/甲.rs")).unwrap();
    for code in ['o', 'd'] {
        let key = KeyEvent::new(KeyCode::Char(code), KeyModifiers::CONTROL);
        app.handle(Event::Key(key));
    }
    assert_eq!(app.link.opener.asked(), None, "`Ctrl+D` 是人翻半页的习惯");
    press(&mut app, KeyCode::Char('o'));
    assert_eq!(app.link.opener.asked(), Some((What::Open, file.as_path())));
    press(&mut app, KeyCode::Char('d'));
    assert_eq!(
        app.link.opener.asked(),
        Some((What::Reveal, file.as_path()))
    );
    // 大写锁定着、按着 Shift 的也算。
    let key = KeyEvent::new(KeyCode::Char('O'), KeyModifiers::SHIFT);
    app.handle(Event::Key(key));
    assert_eq!(app.link.opener.asked(), Some((What::Open, file.as_path())));
    assert!(
        app.keys_not_typing(),
        "中文输入法开着也按得到：在这一页关成英文"
    );
}

#[test]
fn the_path_is_clicked_to_open_the_file() {
    let real = Real::new("点我.md");
    let mut app = page(vec![edit(
        &real.text(),
        "c1",
        "a\n",
        &"很多行\n".repeat(60),
    )]);
    screen(&mut app, 140);
    let path = app.screen.files_page.path;
    assert!(path.width > 0 && path.height == 1);
    let at = (path.right() - 1, path.y);
    assert!(!app.pointing());
    assert_eq!(underlined(&mut app, path), 0, "平时不带下划线");
    mouse(&mut app, MouseEventKind::Moved, at);
    assert!(app.pointing(), "指针变手");
    // 「点我」两个宽字的后半格不单独写给终端。
    let cells = usize::from(path.width) - 2;
    assert_eq!(underlined(&mut app, path), cells, "整个路径，不多不少");
    mouse(&mut app, MouseEventKind::Moved, (path.right(), path.y));
    assert!(!app.pointing(), "后面的 `+a -r` 不算");
    assert_eq!(underlined(&mut app, path), 0, "挪开就去掉");
    mouse(&mut app, MouseEventKind::Down(MouseButton::Right), at);
    assert_eq!(app.link.opener.asked(), None, "只认左键");
    mouse(&mut app, MouseEventKind::Down(MouseButton::Left), at);
    assert_eq!(
        app.link.opener.asked(),
        Some((What::Open, real.0.as_path()))
    );
    // 滚上去看不到路径了：那一行是差异，不能点。
    press(&mut app, KeyCode::End);
    screen(&mut app, 140);
    assert!(app.screen.files_page.path.is_empty());
}

#[test]
fn a_file_in_the_trash_is_not_opened_even_if_something_is_there_again() {
    let real = Real::new("删了.md");
    let path = real.text();
    let steps = || vec![edit(&path, "c1", "a\n", "b\n"), trash(&path)];
    let mut app = page(steps());
    let words = app.config.text.files.clone();
    let text = screen(&mut app, 140);
    for [_, what] in &words.file_hints {
        assert!(!text.contains(what.as_str()), "不写「{what}」：\n{text}");
    }
    assert!(app.screen.files_page.path.is_empty(), "路径也不能点");
    for key in ['o', 'd'] {
        app.typing.notice = None;
        press(&mut app, KeyCode::Char(key));
        assert_eq!(app.link.opener.asked(), None, "按 {key} 不交给谁");
        assert_eq!(
            notice(&app),
            Some(app.config.text.open.missing.replace("{path}", &path))
        );
    }
    // 后来又写回来了：照常能开。
    let mut again = steps();
    again.push(edit(&path, "c2", "b\n", "c\n"));
    let mut app = page(again);
    let text = screen(&mut app, 140);
    assert!(text.contains(&words.file_hints[0][1]), "{text}");
    press(&mut app, KeyCode::Char('o'));
    assert_eq!(
        app.link.opener.asked(),
        Some((What::Open, real.0.as_path()))
    );
}

#[test]
fn a_file_that_is_gone_says_so_on_the_page() {
    let gone = std::env::temp_dir().join("没有 这个文件.md");
    let shown = gone.display().to_string();
    for key in ['o', 'd'] {
        let mut app = page(vec![edit(&shown, "c1", "a\n", "b\n")]);
        let missing = app.config.text.open.missing.replace("{path}", &shown);
        press(&mut app, KeyCode::Char(key));
        assert_eq!(said(&mut app), missing);
        assert!(screen(&mut app, 140).contains(&missing), "画在这一页上");
    }
}

#[test]
fn what_could_not_be_opened_and_what_was_selected_instead_are_told() {
    let real = Real::new("没程序.md");
    let mut app = page(vec![edit(&real.text(), "c1", "a\n", "b\n")]);
    let words = app.config.text.clone();
    press(&mut app, KeyCode::Char('o'));
    let nothing = words.shown.no_program.replace("{path}", &real.text());
    assert_eq!(said(&mut app), nothing, "单元测试里一个程序都没有");
    app.files_said(Path::new("/w/a.exe"), Outcome::Selected);
    assert_eq!(notice(&app), Some(words.files.selected));
    app.typing.notice = None;
    app.files_said(Path::new("/w/a.md"), Outcome::Done);
    assert_eq!(notice(&app), None, "开了的不说话");
}

#[test]
fn a_double_click_opens_once() {
    let mut opener = crate::launch::opener::Opener::default();
    let path = std::env::temp_dir().join("没有 这个文件.md");
    let gap = Duration::from_secs(60);
    for _ in 0..5 {
        opener.ask(What::Open, path.clone(), gap);
    }
    opener.ask(What::Reveal, path.clone(), gap);
    let end = Instant::now() + Duration::from_secs(5);
    let mut done = 0;
    while done < 2 && Instant::now() < end {
        done += usize::from(opener.take().is_some());
        std::thread::sleep(Duration::from_millis(5));
    }
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(done, 2, "打开一回、选中一回");
    assert!(opener.take().is_none(), "同一件接着要的不再做");
}

#[test]
fn going_back_is_the_last_key_hint_to_go() {
    let mut app = page(vec![edit("/w/alpha.rs", "c1", "a\n", "b\n")]);
    let words = app.config.text.files.clone();
    let mut hints = words.hints.clone();
    let [key, what] = hints.pop().unwrap();
    let back = format!("{key} {what}");
    assert!(key == "Esc", "最后一条是怎么出去");
    hints.extend(words.file_hints);
    let mut most = usize::MAX;
    for width in (10..=100).rev() {
        let text = screen(&mut app, width);
        let line = text.lines().last().unwrap().trim_end().to_string();
        assert!(line.ends_with(&back), "{width} 列：「{line}」");
        // 别的从后往前整条去掉：留着的是最前面的几条，越窄越少。
        let shown = hints
            .iter()
            .take_while(|[k, w]| line.contains(&format!("{k} {w}")))
            .count();
        let left: usize = line.split_whitespace().count();
        let words = |n: usize| -> usize {
            let all = hints[..n].iter().flatten().chain([&back]);
            all.map(|t| t.split_whitespace().count()).sum()
        };
        assert_eq!(left, words(shown), "{width} 列没有半截的：「{line}」");
        assert!(shown <= most, "{width} 列：「{line}」");
        most = shown;
    }
    assert_eq!(most, 0, "只剩它了");
}
