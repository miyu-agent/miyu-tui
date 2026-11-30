//! 包的块挂进挂载位（蓝图「挂载位」第 6 条，SL-4，W-1286；2026-11-30 主人定「终端也跟」）：侧边栏的块是 `side` 的部件、
//! 底栏的块是 `footer` 的部件，部件名 `pkg:<包>/<块>`，和自带的一样照配置排先后、藏、限行数；没写进配置的排在自带的后面。

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use serde_json::json;

use crate::config::slots::Slot;
use crate::widgets::Block;

fn slot(part: &str, shown: bool, rows: u16) -> Slot {
    Slot {
        part: part.into(),
        shown,
        rows,
    }
}

fn block(package: &str, id: &str, place: &str, title: &str, content: serde_json::Value) -> Block {
    crate::widgets::block(&json!({
        "package": package, "id": id, "place": place, "source": package, "title": title,
        "running": true, "content": content
    }))
    .expect("读得出")
}

/// 构建（侧边栏，一张长列表）、天气（侧边栏一句字）、底栏两格。
fn with_blocks() -> crate::app::App {
    let (mut app, _sent) = crate::app::test_support::app();
    app.boxes.welcome_known = true;
    app.boxes.personas_known = true;
    app.talk.transcript.session = Some("s1".into());
    // 说过一句：不在首页（首页没有侧边栏）。
    let said = crate::transcript::Entry::new(1, crate::transcript::Kind::User, "你好".into());
    app.talk.transcript.entries.push(said);
    let items: Vec<serde_json::Value> = (0..8)
        .map(|i| json!({"title": format!("#{i}"), "state": "todo"}))
        .collect();
    app.link.widgets.listed(vec![
        block(
            "ci",
            "builds",
            "sidebar",
            "构建",
            json!([{"type": "list", "items": items}]),
        ),
        block(
            "wx",
            "now",
            "sidebar",
            "天气",
            json!([{"type": "text", "text": "晴转多云"}]),
        ),
        block(
            "wx",
            "cell",
            "status",
            "天气",
            json!([{"type": "text", "text": "晴21度"}]),
        ),
        block(
            "ci",
            "cell",
            "status",
            "构建",
            json!([{"type": "text", "text": "构建3条"}]),
        ),
    ]);
    app
}

/// 画一帧，交回每一行；`side` 的只取侧边栏那几列（竖线右边）。
fn rows(app: &mut crate::app::App, side: bool) -> Vec<String> {
    let (width, height) = (160, 60);
    let mut term = Terminal::new(TestBackend::new(width, height)).unwrap();
    term.draw(|f| crate::ui::draw(f, app)).unwrap();
    let buffer = term.backend().buffer().clone();
    let from = if side {
        width - app.config.layout.sidebar_width
    } else {
        0
    };
    (0..height)
        .map(|y| {
            let mut line = String::new();
            let mut skip = false;
            for x in from..width {
                let symbol = buffer[(x, y)].symbol();
                if !std::mem::take(&mut skip) {
                    line.push_str(symbol);
                    skip = unicode_width::UnicodeWidthStr::width(symbol) == 2;
                }
            }
            line.trim().to_string()
        })
        .collect()
}

fn find(lines: &[String], what: &str) -> Option<usize> {
    lines.iter().position(|l| l.starts_with(what))
}

#[test]
fn sidebar_blocks_are_parts_that_the_side_config_orders_hides_and_caps() {
    let mut app = with_blocks();
    let untitled = app.config.text.untitled.clone();
    let cwd = app.config.text.side_cwd.clone();
    // 没配：排在自带的后面，块之间照核心推来的先后。
    let side = rows(&mut app, true);
    let joined = side.join("\n");
    let (ci, wx) = (find(&side, "构建 · ci"), find(&side, "天气 · wx"));
    let (ci, wx) = (ci.expect(&joined), wx.expect(&joined));
    assert!(find(&side, &cwd).expect(&joined) < ci, "{joined}");
    assert!(ci < wx, "{joined}");
    // 配了：构建排到最前、限 3 行，天气藏起来。
    app.config.layout.side = vec![slot("pkg:ci/builds", true, 3), slot("pkg:wx/now", false, 0)];
    let side = rows(&mut app, true);
    let joined = side.join("\n");
    let ci = find(&side, "构建 · ci").expect(&joined);
    let session = find(&side, &untitled).expect(&joined);
    assert!(ci < session, "写了的排在自带的前面：\n{joined}");
    assert_eq!(side[ci + 3], "", "连标题 3 行，下面空一行：\n{joined}");
    assert_eq!(
        side[ci..ci + 3].iter().filter(|l| l.contains('…')).count(),
        1,
        "只有一行省略：\n{joined}"
    );
    assert!(
        side[ci + 2].starts_with("… 还有"),
        "块照限的行数自己收（列表收成「还有 N 项」），不是挂载位硬截：\n{joined}"
    );
    assert!(
        find(&side, "天气 · wx").is_none(),
        "藏起来的不画：\n{joined}"
    );
}

#[test]
fn footer_blocks_are_parts_that_the_footer_config_orders_and_hides() {
    let mut app = with_blocks();
    let footer = |app: &mut crate::app::App| {
        let all = rows(app, false);
        all.into_iter()
            .find(|l| l.contains("晴21度") || l.contains("构建3条"))
            .unwrap_or_default()
    };
    // 没配：照核心推来的先后。
    let line = footer(&mut app);
    let (wx, ci) = (line.find("晴21度"), line.find("构建3条"));
    assert!(wx.is_some() && ci.is_some() && wx < ci, "{line}");
    // 配了：构建排前面；藏起天气。
    app.config.layout.footer = vec![slot("pkg:ci/cell", true, 0)];
    let line = footer(&mut app);
    let (wx, ci) = (line.find("晴21度"), line.find("构建3条"));
    assert!(ci.is_some() && wx.is_some() && ci < wx, "{line}");
    app.config.layout.footer = vec![slot("pkg:wx/cell", false, 0)];
    let line = footer(&mut app);
    assert!(
        line.contains("构建3条") && !line.contains("晴21度"),
        "{line}"
    );
}
