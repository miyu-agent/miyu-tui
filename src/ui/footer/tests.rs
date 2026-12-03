use ratatui::text::Span;

use super::{
    Model, Part, fit, left_line, level_label, middle, model_spans, split, unmasked, visible_url,
};

#[test]
fn a_narrow_left_side_is_clipped_with_an_ellipsis() {
    // 2026-09-29 28 列实测：`▣ 工作区 · deepseek-v4.` 硬截，没有 `…`。
    let spans = vec![
        Span::raw("▣ 工作区"),
        Span::raw(" · "),
        Span::raw("deepseek-v4.1-flash"),
        Span::raw(" dev"),
    ];
    assert_eq!(
        left_line(spans.clone(), 40).to_string(),
        "▣ 工作区 · deepseek-v4.1-flash dev"
    );
    let clipped = left_line(spans, 22).to_string();
    assert_eq!(
        clipped, "▣ 工作区 · deepseek-v…",
        "占满 22 列，最后一格是 …"
    );
}

#[test]
fn the_button_sits_in_the_middle_of_the_gap() {
    // 左 20 列、右 30 列、宽 100：空当是第 22 列到第 68 列，按钮 10 列放正中。
    assert_eq!(middle(20, 30, 10, 100), Some(22 + (46 - 10) / 2));
    assert_eq!(middle(20, 30, 50, 100), None, "放不下");
}

fn part(keep: u8, text: &'static str) -> Part {
    Part::new(keep, vec![Span::raw(text)])
}

fn shown(spans: Vec<Span<'static>>) -> String {
    spans.iter().map(|s| s.content.as_ref()).collect()
}

#[test]
fn fit_drops_the_least_kept_first_and_keeps_the_order() {
    let parts = || {
        vec![
            part(2, "回复中 3s"),
            part(0, "200 tok/s"),
            part(3, "1.7k/1M"),
            part(1, "Σ3k"),
        ]
    };
    assert_eq!(
        shown(fit(parts(), 100)),
        "回复中 3s · 200 tok/s · 1.7k/1M · Σ3k"
    );
    // 放不下：先丢速度，再丢累计。
    assert_eq!(shown(fit(parts(), 25)), "回复中 3s · 1.7k/1M · Σ3k");
    assert_eq!(shown(fit(parts(), 20)), "回复中 3s · 1.7k/1M");
    assert_eq!(shown(fit(parts(), 8)), "1.7k/1M");
    // 上下文都放不下了：比它先丢的一格也不写（2026-12-01 起从右往左整段收，照 LiteMiyu）。
    assert_eq!(shown(fit(parts(), 3)), "");
    assert_eq!(shown(fit(parts(), 2)), "");
}

/// 2026-12-01 主人：「如果窗口过窄，就按照现在litemiyu的逻辑缩略」。LiteMiyu 从右往左整段收：头一格放不下的，比它先丢的
/// 短格子也不拿来补空（原来 2026-10-11 定的是跳过长的、短的照放，花费写着、累计却不见了）。
#[test]
fn a_part_that_does_not_fit_drops_the_parts_that_go_before_it() {
    let parts = vec![
        part(4, "342.6k/1M(32.7%)"),
        part(2, "¥12.34 · $0.56 · €0.78"),
        part(3, "Σ27.5M(C97%)"),
    ];
    // 累计放不下：比它先丢的花费哪怕放得下也不写。
    let short = || {
        vec![
            part(4, "342.6k/1M(32.7%)"),
            part(3, "Σ27.5M(C97%)"),
            part(2, "¥1"),
        ]
    };
    assert_eq!(shown(fit(short(), 22)), "342.6k/1M(32.7%)");
    assert_eq!(shown(fit(short(), 34)), "342.6k/1M(32.7%) · Σ27.5M(C97%)");
    assert_eq!(
        shown(fit(parts, 34)),
        "342.6k/1M(32.7%) · Σ27.5M(C97%)",
        "长的花费放不下，照旧只丢它"
    );
}

#[test]
fn a_crowded_line_shortens_the_model_before_dropping_numbers() {
    // 2026-12-01 主人：「如果窗口过窄，就按照现在litemiyu的逻辑缩略」。先后：模型编号只写最后一段 → 界面块 → 花费 → 累计 →
    // 权限级别的字 → 供应商名 → 上下文。模型编号先缩照 2026-10-11 项目主人定的（LiteMiyu 也是这样）：空出的地方给右边。
    // 格子的 `keep` 照真的：界面块 0、花费 2、累计 3、上下文 4（`usage_cell::KEEP_*`）。
    let full = || {
        vec![
            Span::raw("▣ 工作区 · "),
            Span::raw("relaypass/relay-pass/deepseek-v4.1-flash dev · max"),
        ]
    };
    let short = || {
        vec![
            Span::raw("▣ 工作区 · "),
            Span::raw("deepseek-v4.1-flash dev · max"),
        ]
    };
    let cells = || {
        vec![
            part(0, "build ok"),
            part(4, "342.6k/1M(34.3%)"),
            part(3, "Σ27.5M(C97.3%)"),
            part(2, "¥0.12"),
        ]
    };
    let iconic = || vec![Span::raw("▣"), Span::raw(" deepseek-v4.1-flash dev · max")];
    let bare = || vec![Span::raw("▣"), Span::raw(" deepseek-v4.1-flash · max")];
    let lefts = || [full(), short(), iconic(), bare()];
    let at = |width: u16| {
        let (left, right, _) = split(lefts(), cells(), 0, width);
        (left.to_string(), right.to_string())
    };
    let all = "build ok · 342.6k/1M(34.3%) · Σ27.5M(C97.3%) · ¥0.12";
    let (left, right) = at(140);
    assert!(left.contains("relaypass/"), "宽的照旧写全：{left}");
    assert_eq!(right, all);
    let worded = "▣ 工作区 · deepseek-v4.1-flash dev · max";
    // 先缩模型编号，右边照旧全写。
    assert_eq!(at(95), (worded.into(), all.into()));
    // 再窄：界面块先丢。
    assert_eq!(
        at(85),
        (
            worded.into(),
            "342.6k/1M(34.3%) · Σ27.5M(C97.3%) · ¥0.12".into()
        )
    );
    // 再窄：花费。
    assert_eq!(
        at(80),
        (worded.into(), "342.6k/1M(34.3%) · Σ27.5M(C97.3%)".into())
    );
    // 再窄：累计比权限级别的字先丢。
    assert_eq!(at(70), (worded.into(), "342.6k/1M(34.3%)".into()));
    // 再窄：权限级别的字收掉、只留图标（2026-10-18 项目主人），供应商名还在。
    assert_eq!(
        at(50),
        (
            "▣ deepseek-v4.1-flash dev · max".into(),
            "342.6k/1M(34.3%)".into()
        )
    );
    // 最窄：供应商名也收掉，上下文留到最后。
    assert_eq!(
        at(46),
        (
            "▣ deepseek-v4.1-flash · max".into(),
            "342.6k/1M(34.3%)".into()
        )
    );
}

/// 收掉了权限级别的字，空出来的地方不拿来补回累计：先后是累计在前、字在后（2026-12-01 主人）。
#[test]
fn dropping_the_level_words_does_not_bring_the_total_back() {
    let worded = || vec![Span::raw("▣ 一个很长的权限级别名字 · "), Span::raw("m p")];
    let iconic = || vec![Span::raw("▣"), Span::raw(" m p")];
    let bare = || vec![Span::raw("▣"), Span::raw(" m")];
    let lefts = || [worded(), worded(), iconic(), bare()];
    let cells = || vec![part(4, "1k/1M(0.1%)"), part(3, "Σ5k")];
    // 字连上下文放不下（30 + 2 + 11 > 40），收了字以后（5 + 2 + 11 + 3 + 3 ≤ 40）累计本来也放得下。
    let (left, right, _) = split(lefts(), cells(), 0, 40);
    assert_eq!(left.to_string(), "▣ m p");
    assert_eq!(right.to_string(), "1k/1M(0.1%)");
}

#[test]
fn cooling_says_how_long_until_it_is_back_and_goes_away_on_time() {
    // 「配置与模型」第 7 条，核心 8-9。
    let texts = crate::config::Config::builtin().unwrap().text.models;
    let now: jiff::Timestamp = "2026-10-01T08:00:00Z".parse().unwrap();
    let at = |s: &str| Some(s.parse::<jiff::Timestamp>().unwrap());
    assert_eq!(
        super::cooling_word(None, now, &texts).as_deref(),
        Some("模型均在冷却")
    );
    assert_eq!(
        super::cooling_word(at("2026-10-01T08:01:10Z"), now, &texts).as_deref(),
        Some("模型均在冷却，2 分钟后恢复"),
        "向上取整"
    );
    assert_eq!(
        super::cooling_word(at("2026-10-01T07:59:00Z"), now, &texts),
        None,
        "到点了变回原样"
    );
}

#[test]
fn an_icon_only_level_drops_the_dot_too() {
    // 2026-10-19 项目主人：窄了收掉「开放权限」这几个字以后，后面那个「·」也收掉。
    assert_eq!(
        level_label(Some("▣ "), "开放权限", true),
        ("▣ 开放权限".to_string(), " · ".to_string())
    );
    assert_eq!(
        level_label(Some("▣ "), "开放权限", false),
        ("▣".to_string(), " ".to_string())
    );
    assert_eq!(
        level_label(None, "开放权限", false),
        ("开放权限".to_string(), " · ".to_string()),
        "没有图标的照旧写字"
    );
}

#[test]
fn a_shortened_model_keeps_the_provider_name_until_last() {
    // 2026-10-19 项目主人：宽度不够时供应商信息也可以隐藏；2026-10-23 改成最后才收（「最后再缩，而不是一开始就缩」）。
    let model = || "relaypass/relay-pass/deepseek-v4.1-flash".to_string();
    assert_eq!(
        shown(model_spans(model(), "gateway", Model::Full)),
        "relaypass/relay-pass/deepseek-v4.1-flash gateway"
    );
    assert_eq!(
        shown(model_spans(model(), "gateway", Model::Short)),
        "deepseek-v4.1-flash gateway"
    );
    assert_eq!(
        shown(model_spans(model(), "gateway", Model::Bare)),
        "deepseek-v4.1-flash"
    );
}

/// 用量那一格卡住时的几截只隔一个空格（`tight`），放不下先收「用了多少 / 线」（「框下面那一行」用量那一格）。
#[test]
fn tight_parts_join_with_a_space_and_drop_by_keep() {
    let tight = |keep: u8, text: &'static str| {
        let mut p = part(keep, text);
        p.tight = true;
        p
    };
    let parts = || {
        vec![
            part(5, "上下文压缩失败"),
            tight(3, "203k/190k"),
            tight(5, "压缩"),
        ]
    };
    assert_eq!(shown(fit(parts(), 40)), "上下文压缩失败 203k/190k 压缩");
    assert_eq!(shown(fit(parts(), 20)), "上下文压缩失败 压缩");
}

/// 左段两件照配置排（「挂载位」第 4 条 SL-2）：换先后时中间是 ` · `，藏起来的不写，空的不留分隔。
#[test]
fn the_left_side_follows_the_configured_order() {
    use crate::config::slots::Slot;
    let slot = |part: &str, hidden: bool| Slot {
        part: part.into(),
        shown: !hidden,
        rows: 0,
    };
    let joined = |config: &[Slot], model: Vec<Span<'static>>| -> String {
        let level = (vec![Span::raw("L")], " ".to_string());
        super::arranged(config, level, model)
            .iter()
            .map(|s| s.content.to_string())
            .collect()
    };
    let model = || vec![Span::raw("M")];
    assert_eq!(joined(&[], model()), "L M", "出厂：权限级别接它自己的分隔");
    let sep = crate::sheet::sep();
    assert_eq!(joined(&[slot("model", false)], model()), format!("M{sep}L"));
    assert_eq!(joined(&[slot("level", true)], model()), "M");
    assert_eq!(joined(&[], Vec::new()), "L", "没有模型不留分隔");
}

/// 底栏写的地址（W-1318）：控制字符、换行、零宽、方向控制符写成 `%XX`，看到的主机名和真的一样；别的字（中文路径）照原样。
#[test]
fn hidden_characters_in_an_address_are_shown_as_percent_codes() {
    assert_eq!(
        visible_url("https://a.com/x\u{1b}[2Jy"),
        "https://a.com/x%1B[2Jy"
    );
    assert_eq!(visible_url("https://a.com/\nnext"), "https://a.com/%0Anext");
    assert_eq!(
        visible_url("https://evil.com\u{202E}moc.elgoog"),
        "https://evil.com%E2%80%AEmoc.elgoog"
    );
    assert_eq!(
        visible_url("https://a\u{200B}b.com"),
        "https://a%E2%80%8Bb.com"
    );
    assert_eq!(
        visible_url("https://例子.com/路径"),
        "https://例子.com/路径"
    );
    // 看不见的填充字、异体选择符、标签字符（LiteMiyu 的帮手查出来的）。
    assert_eq!(
        visible_url("https://a\u{3164}.com"),
        "https://a%E3%85%A4.com"
    );
    assert_eq!(
        visible_url("https://a\u{FE0F}.com"),
        "https://a%EF%B8%8F.com"
    );
    assert_eq!(
        visible_url("https://a\u{E0041}.com"),
        "https://a%F3%A0%81%81.com"
    );
    assert_eq!(
        visible_url("https://a\u{034F}\u{180E}.com"),
        "https://a%CD%8F%E1%A0%8E.com"
    );
}

/// 主机那一段带 `@` 的：最后一个 `@` 以前换成省略号，看到的就是真的主机；路径里的 `@`、别的协议不动。
#[test]
fn credentials_in_the_host_are_folded_away() {
    let dots = crate::sheet::ellipsis();
    assert_eq!(
        unmasked("https://good.example.com-login-secure@evil.example/a"),
        format!("https://{dots}@evil.example/a")
    );
    assert_eq!(
        unmasked("http://u:p@x@evil.example?q"),
        format!("http://{dots}@evil.example?q")
    );
    assert_eq!(unmasked("https://a.com/@user"), "https://a.com/@user");
    assert_eq!(unmasked("mailto:me@a.com"), "mailto:me@a.com");
    assert_eq!(unmasked("https://a.com"), "https://a.com");
}
