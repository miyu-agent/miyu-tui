//! 正文里的链接只写标题（W-1318，2026-12-03 项目主人）：指针停在链接上时底栏换成它的地址，挪开了照旧；界面自己挂的
//! 地址（展示的卡片、语音条）不写。

use ratatui::Terminal;
use ratatui::backend::TestBackend;

/// 画一屏，一行一个字符串。
fn screen(app: &mut crate::app::App) -> Vec<String> {
    let mut term = Terminal::new(TestBackend::new(100, 24)).unwrap();
    term.draw(|f| crate::ui::draw(f, app)).unwrap();
    let buf = term.backend().buffer().clone();
    (0..buf.area.height)
        .map(|y| (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect())
        .collect()
}

fn ready() -> crate::app::App {
    let (mut app, _sent) = crate::app::test_support::app();
    app.boxes.welcome_known = true;
    app.boxes.personas_known = true;
    app
}

#[test]
fn hovering_a_link_shows_its_address_in_the_footer() {
    let mut app = ready();
    let plain = screen(&mut app);
    let url = "https://github.com/tokio-rs/tokio";
    app.screen.view.hover_link = Some(url.into());
    let hovered = screen(&mut app);
    let row = hovered
        .iter()
        .position(|l| l.contains(url))
        .expect("停在链接上：底栏写地址");
    assert_ne!(plain[row], hovered[row], "换掉的是底栏那一行");
    let changed: Vec<usize> = (0..plain.len())
        .filter(|&y| plain[y] != hovered[y])
        .collect();
    assert_eq!(changed, [row], "别的行不动");
    app.screen.view.hover_link = Some(format!("{}x/1", crate::shown_files::SCHEME));
    assert_eq!(screen(&mut app), plain, "展示的卡片挂的地址不写");
    app.screen.view.hover_link = None;
    assert_eq!(screen(&mut app), plain, "挪开了照旧");
}

#[test]
fn a_long_address_is_clipped_to_the_footer() {
    let mut app = ready();
    let url = format!("https://example.com/{}", "a".repeat(200));
    app.screen.view.hover_link = Some(url);
    let shown = screen(&mut app);
    let row = shown
        .iter()
        .find(|l| l.contains("https://example.com/aaa"))
        .expect("底栏写地址");
    assert!(
        row.trim_end().ends_with(&crate::sheet::ellipsis()),
        "放不下的截掉后面、写省略号：{row}"
    );
}
