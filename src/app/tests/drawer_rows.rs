//! 抽屉开着时框下面那一行、运行状态行和排队的消息让给抽屉（发版前 check 44，2026-11-12 项目主人：「claudecode 的 tui
//! 在弹出确认抽屉的时候不是仅替换掉输入框」）。

use std::time::Instant;

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use serde_json::json;

use crate::drawer::{Asked, Drawer};

#[test]
fn an_open_drawer_takes_the_footer_and_the_running_rows() {
    let (mut app, _sent) = crate::app::test_support::app();
    app.boxes.welcome_known = true;
    app.boxes.personas_known = true;
    app.talk.transcript.user("在吗".into(), Vec::new());
    app.talk.transcript.running = Some(Instant::now());
    let mut term = Terminal::new(TestBackend::new(100, 24)).unwrap();
    term.draw(|f| crate::ui::draw(f, &mut app)).unwrap();
    let plain = app.screen.areas;
    assert_eq!(
        (plain.footer.height, plain.pulse.height),
        (1, 1),
        "没开抽屉照旧"
    );
    // 一道选项很多的题：抽屉排得满它能占的行数。
    let options: Vec<_> = (1..=30)
        .map(|i| json!({"label": format!("选项{i}")}))
        .collect();
    let asked: Asked = serde_json::from_value(json!({
        "call_id": "q1",
        "questions": [{"question": "挑一个", "options": options}],
    }))
    .unwrap();
    app.talk.drawers.reopen(Drawer::question(None, asked));
    term.draw(|f| crate::ui::draw(f, &mut app)).unwrap();
    let open = app.screen.areas;
    assert_eq!(open.footer.height, 0, "框下面那一行让给抽屉");
    assert_eq!(
        (open.pulse.height, open.queued.height),
        (0, 0),
        "运行状态行让给抽屉"
    );
    assert_eq!(open.frame.bottom(), 24, "抽屉贴到最底下");
    assert_eq!(open.body.bottom() + 1, open.frame.y, "上面只空一行");
    // 半屏（24 / 2 - 2 = 10 行）再加让出来的三行（框下面那一行、运行状态行和它上下的空行少掉的两行）。
    assert_eq!(open.text.height, 13, "让出几行抽屉就多几行");
    let bottom: String = (0..100)
        .map(|x| term.backend().buffer()[(x, 23)].symbol().to_string())
        .collect();
    assert!(
        !bottom.contains("权限"),
        "最底下一行是抽屉的边，不是框下面那一行：{bottom}"
    );
}

/// 抽屉开着时往上翻正文，抽屉滑出去、让开了，框下面那一行也不回来（2026-12-07 主人经 LiteMiyu 转来：「我向上滚，就又会
/// 出现footer」，容易误点）：原来让开以后照没开抽屉排，框下面那一行、运行状态行又画出来，点得到权限、用量那几格。
#[test]
fn scrolling_up_past_the_drawer_does_not_bring_the_footer_back() {
    let (mut app, _sent) = crate::app::test_support::app();
    app.boxes.welcome_known = true;
    app.boxes.personas_known = true;
    for i in 0..40 {
        app.talk.transcript.user(format!("第 {i} 句"), Vec::new());
    }
    app.talk.transcript.running = Some(Instant::now());
    let mut term = Terminal::new(TestBackend::new(100, 24)).unwrap();
    let bottom = |term: &Terminal<TestBackend>| -> String {
        (0..100)
            .map(|x| term.backend().buffer()[(x, 23)].symbol().to_string())
            .collect()
    };
    term.draw(|f| crate::ui::draw(f, &mut app)).unwrap();
    assert_eq!(
        app.screen.areas.footer.y, 23,
        "没开抽屉时最底下是框下面那一行"
    );
    let footer = bottom(&term);
    assert!(!footer.trim().is_empty(), "框下面那一行有字：{footer:?}");
    let asked: Asked = serde_json::from_value(json!({
        "call_id": "q1",
        "questions": [{"question": "挑一个", "options": [{"label": "甲"}, {"label": "乙"}]}],
    }))
    .unwrap();
    app.talk.drawers.reopen(Drawer::question(None, asked));
    term.draw(|f| crate::ui::draw(f, &mut app)).unwrap();
    // 翻几页（同按 `PgUp`）：先把抽屉滑出去，再翻正文（「确认和提问的抽屉」第 4a 条）。每翻一下画一帧，抽屉几行是画的
    // 时候记的。
    for _ in 0..4 {
        app.screen.view.page(false);
        term.draw(|f| crate::ui::draw(f, &mut app)).unwrap();
        let a = app.screen.areas;
        assert_eq!(a.footer.height, 0, "翻着的时候框下面那一行也不回来");
        assert_eq!(
            (a.pulse.height, a.queued.height),
            (0, 0),
            "运行状态行也不回来"
        );
        assert_ne!(bottom(&term), footer, "最底下不是框下面那一行");
    }
    assert!(
        app.screen.view.top.is_some(),
        "确实翻上去了，抽屉让开了：{:?}",
        app.screen.view.slide
    );
    assert_eq!(
        (app.screen.areas.usage_cell, app.screen.areas.button),
        Default::default(),
        "框下面那几格点不到"
    );
}

/// 抽屉开着时子代理状态行照画，但悬停不亮、点了不切（2026-12-07 主人经 LiteMiyu 转来：抽屉开着时底下那几样容易误触）。
#[test]
fn the_agents_line_does_not_answer_the_mouse_while_a_drawer_is_open() {
    use ratatui::crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
    use ratatui::layout::Rect;
    let (mut app, _sent) = crate::app::test_support::app();
    let at = |kind| MouseEvent {
        kind,
        column: 10,
        row: 21,
        modifiers: KeyModifiers::NONE,
    };
    app.screen.areas.agents = Rect::new(0, 20, 80, 3);
    app.mouse(at(MouseEventKind::Moved));
    assert_eq!(app.screen.agents_hover, Some(1), "没开抽屉照旧悬停");
    let asked: Asked = serde_json::from_value(json!({
        "call_id": "q1",
        "questions": [{"question": "挑一个", "options": [{"label": "甲"}]}],
    }))
    .unwrap();
    app.talk.drawers.reopen(Drawer::question(None, asked));
    for kind in [
        MouseEventKind::Moved,
        MouseEventKind::Down(MouseButton::Left),
        MouseEventKind::ScrollUp,
    ] {
        app.mouse(at(kind));
        assert_eq!(app.screen.agents_hover, None, "抽屉开着不亮：{kind:?}");
        assert!(app.talk.drawers.open(), "抽屉还开着：{kind:?}");
    }
    assert_eq!(app.screen.view.slide.by, 0, "在子代理状态行上滚不滑抽屉");
}
