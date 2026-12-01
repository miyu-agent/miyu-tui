//! 拆散成按键的鼠标上报认回鼠标（`stray_mouse.rs`）。

use ratatui::crossterm::event::{
    Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};

use super::StrayMouse;

fn key(code: KeyCode, modifiers: KeyModifiers) -> Event {
    Event::Key(KeyEvent::new(code, modifiers))
}

/// 拆散了的一串照字一个个按键：`ESC` 读成单独的 `Esc`，大写字母带 Shift（crossterm 在 Unix 上的读法）。
fn typed(text: &str) -> Vec<Event> {
    text.chars()
        .map(|c| match c {
            '\x1b' => key(KeyCode::Esc, KeyModifiers::NONE),
            c if c.is_ascii_uppercase() => key(KeyCode::Char(c), KeyModifiers::SHIFT),
            c => key(KeyCode::Char(c), KeyModifiers::NONE),
        })
        .collect()
}

fn feed(strays: &mut StrayMouse, events: Vec<Event>) -> Vec<Event> {
    let mut out: Vec<Event> = events.into_iter().flat_map(|e| strays.feed(e)).collect();
    out.extend(strays.expire());
    out
}

fn moved(column: u16, row: u16) -> Event {
    Event::Mouse(MouseEvent {
        kind: MouseEventKind::Moved,
        column,
        row,
        modifiers: KeyModifiers::NONE,
    })
}

/// 交回的里面打进输入框的字。
fn chars(events: &[Event]) -> String {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Key(KeyEvent {
                code: KeyCode::Char(c),
                kind: KeyEventKind::Press,
                ..
            }) => Some(*c),
            _ => None,
        })
        .collect()
}

#[test]
fn a_mouse_report_split_into_keys_becomes_mouse_again() {
    // 2026-12-01 主人在 Windows Terminal 里点界面，输入框里出现 `[<35;11;23M[<35;10;23M`：打头的 ESC 读丢了。
    let mut strays = StrayMouse::default();
    let got = feed(&mut strays, typed("[<35;11;23M[<35;10;23M"));
    assert_eq!(got, [moved(10, 22), moved(9, 22)]);
    assert!(chars(&got).is_empty());
    // ESC 读成单独的 `Esc`（Unix 上 ESC 落在一次读的末尾）的一样，`Esc` 也不交。
    let got = feed(&mut strays, typed("\x1b[<35;11;23M"));
    assert_eq!(got, [moved(10, 22)]);
    // ESC 和 `[` 读成 Alt+`[` 的一样。
    let mut events = vec![key(KeyCode::Char('['), KeyModifiers::ALT)];
    events.extend(typed("<35;11;23M"));
    assert_eq!(feed(&mut strays, events), [moved(10, 22)]);
}

#[test]
fn clicks_wheels_and_modifiers_come_back_too() {
    let mut strays = StrayMouse::default();
    let got = feed(
        &mut strays,
        typed("[<0;5;7M[<0;5;7m[<65;1;1M[<18;2;3M[<32;4;4M"),
    );
    let kinds: Vec<(MouseEventKind, KeyModifiers)> = got
        .iter()
        .map(|e| match e {
            Event::Mouse(m) => (m.kind, m.modifiers),
            other => panic!("不是鼠标：{other:?}"),
        })
        .collect();
    assert_eq!(
        kinds,
        [
            (MouseEventKind::Down(MouseButton::Left), KeyModifiers::NONE),
            (MouseEventKind::Up(MouseButton::Left), KeyModifiers::NONE),
            (MouseEventKind::ScrollDown, KeyModifiers::NONE),
            (
                MouseEventKind::Down(MouseButton::Right),
                KeyModifiers::CONTROL
            ),
            (MouseEventKind::Drag(MouseButton::Left), KeyModifiers::NONE),
        ]
    );
}

#[test]
fn release_events_in_between_do_not_break_it() {
    // Windows 上每个字按下、松开各一个事件。
    let mut events = Vec::new();
    for event in typed("[<35;11;23M") {
        let Event::Key(press) = event else {
            unreachable!()
        };
        events.push(event);
        events.push(Event::Key(KeyEvent {
            kind: KeyEventKind::Release,
            ..press
        }));
    }
    assert_eq!(feed(&mut StrayMouse::default(), events), [moved(10, 22)]);
}

#[test]
fn what_a_person_types_comes_through_as_it_was() {
    let mut strays = StrayMouse::default();
    for text in [
        "[",
        "[a]",
        "[<3",
        "[<1;2M",
        "[<a;1;1M",
        "a[<1;2;3x",
        "\x1b",
        "\x1bx",
    ] {
        let events = typed(text);
        assert_eq!(feed(&mut strays, events.clone()), events, "{text:?}");
        assert!(!strays.holding(), "{text:?}");
    }
    // 中途断了的，后面紧跟的又是一串上报：前面的照原样，后面的认回鼠标。
    let mut want = typed("[<");
    want.push(moved(0, 0));
    assert_eq!(feed(&mut strays, typed("[<[<35;1;1M")), want);
}

#[test]
fn it_holds_only_while_a_report_could_still_be_coming() {
    let mut strays = StrayMouse::default();
    assert!(strays.feed(typed("[").remove(0)).is_empty());
    assert!(strays.holding(), "`[` 打头先攒着");
    // 等不到下一个：是人按的。
    assert_eq!(strays.expire(), typed("["));
    assert!(!strays.holding());
    let paste = Event::Paste("[<35;1;1M".into());
    assert_eq!(strays.feed(paste.clone()), [paste], "粘贴的照旧");
}
