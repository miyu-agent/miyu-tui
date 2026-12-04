//! 预览块里写什么（蓝图「配置页」第 43c 条）：平常照 pacman 的 `-Si`、`-Qi` 写「键 : 值」，跟着光标换；问的时候写要做的
//! 和「继续？」，做的时候写进度。只交回一行行字，画在 `mod.rs`。

use ratatui::style::Style;
use ratatui::text::{Line, Span};
use unicode_width::UnicodeWidthStr;

use crate::core::{Progress, Stage};
use crate::drawer::size;
use crate::settings::pages::store::approve;
use crate::settings::pages::store::flow::Doing;
use crate::settings::pages::store::{Flow, Info, Item, Local, Remote, Store, StoreTexts, Tab};
use crate::theme;

/// 一行「键 : 值」：键、值、值的样子。
type Pair = (String, String, Style);

/// 平常的预览：光标停的那一个。`from` 是「来源」的几种叫法（`settings.more.package_from`）。装、卸、升级的那几步不写在这里，
/// 画在弹窗里（[`flowing`]，排期第 42 条）。
pub fn lines(
    store: &Store,
    texts: &StoreTexts,
    from: &std::collections::BTreeMap<String, String>,
) -> Vec<Line<'static>> {
    let Some(item) = store.current() else {
        return Vec::new();
    };
    let info = store
        .infos
        .get(&(store.tab == Tab::Source, item.id().to_string()));
    let pairs = match (store.tab, item) {
        (Tab::Source, Item::Remote(p)) => remote(store, p, info, texts),
        (Tab::Installed, Item::Local(p)) => local(store, p, info, texts, from),
        (_, item) => {
            let summary = match item {
                Item::Local(p) => p.summary.clone(),
                Item::Remote(p) => p.summary.clone(),
            };
            let k = |key: &str| StoreTexts::say(&texts.keys, key);
            vec![
                (k("name"), item.name().to_string(), Style::new()),
                (k("summary"), summary, Style::new()),
            ]
        }
    };
    table(pairs)
}

/// 「键 : 值」排成行：键暗色、照最长的对齐；值空的那一行不写。
fn table(pairs: Vec<Pair>) -> Vec<Line<'static>> {
    let pairs: Vec<Pair> = pairs
        .into_iter()
        .filter(|(_, v, _)| !v.is_empty())
        .collect();
    let w = pairs.iter().map(|(k, _, _)| k.width()).max().unwrap_or(0);
    pairs
        .into_iter()
        .map(|(k, v, style)| {
            let pad = " ".repeat(w - k.width());
            Line::from(vec![
                Span::styled(format!("{k}{pad}"), theme::dim()),
                Span::styled(" : ", theme::dim()),
                Span::styled(v, style),
            ])
        })
        .collect()
}

/// 软件源里的一个：名字、版本、说明、作者、上游、软件源、依赖、包含、需要、下载大小、安装后大小、发布时间、下载量。
fn remote(store: &Store, p: &Remote, info: Option<&Info>, texts: &StoreTexts) -> Vec<Pair> {
    let k = |key: &str| StoreTexts::say(&texts.keys, key);
    let v = |key: &str| StoreTexts::say(&texts.values, key);
    let plain = Style::new();
    let mut version = p.version.clone();
    if let Some(had) = p.installed.as_ref().filter(|had| **had != p.version) {
        version.push_str(&v("installed_as").replace("{v}", had));
    }
    let downloads = p.downloads.map(|n| match p.week {
        Some(w) => v("downloads")
            .replace("{n}", &grouped(n))
            .replace("{w}", &grouped(w)),
        None => grouped(n),
    });
    let source = (p.source != "official").then(|| p.source.clone());
    let info = info.cloned().unwrap_or_default();
    vec![
        (k("name"), p.name.clone(), plain),
        (k("version"), version, plain),
        (k("summary"), p.summary.clone(), plain),
        (k("author"), info.author.unwrap_or_default(), plain),
        (
            k("upstream"),
            info.upstream.unwrap_or_default(),
            theme::md_url(),
        ),
        (k("license"), info.license.unwrap_or_default(), plain),
        (k("source"), source.unwrap_or_default(), plain),
        deps(
            store,
            k("depends"),
            &p.depends,
            p.installed.is_some(),
            texts,
        ),
        (
            k("required_by"),
            names(store, &store.required_by(&p.id), texts),
            plain,
        ),
        (k("provides"), provides(&p.provides, texts), plain),
        (k("needs"), info.needs.join(&v("sep")), theme::warn()),
        (
            k("download"),
            info.download.map(size).unwrap_or_default(),
            plain,
        ),
        (
            k("installed_size"),
            info.size.map(size).unwrap_or_default(),
            plain,
        ),
        (k("published"), date(p.published.as_deref()), plain),
        (k("downloads"), downloads.unwrap_or_default(), plain),
    ]
}

/// 装着的一个：名字、版本、说明、作者、上游、来源、安装时间、安装后大小、依赖、被依赖、包含、需要、设置。
fn local(
    store: &Store,
    p: &Local,
    info: Option<&Info>,
    texts: &StoreTexts,
    from: &std::collections::BTreeMap<String, String>,
) -> Vec<Pair> {
    let k = |key: &str| StoreTexts::say(&texts.keys, key);
    let v = |key: &str| StoreTexts::say(&texts.values, key);
    let plain = Style::new();
    let info = info.cloned().unwrap_or_default();
    let (version, style) = match store.upgrades.get(&p.id) {
        Some(to) => {
            let up = StoreTexts::say(&texts.states, "upgrade_to").replace("{to}", to);
            (format!("{}  {up}", p.version), theme::accent())
        }
        None => (p.version.clone(), plain),
    };
    let named = |f: &String| from.get(f).cloned().unwrap_or_else(|| f.clone());
    let came = info.from.as_ref().map(named);
    // 它盖住的那一份（核心 SD-1）：「系统安装 1.3.0」，那份更新的接着写卸掉这份就换回它。
    let (covers, covers_style) = match &p.covers {
        Some(c) => {
            let mut text = format!("{} {}", named(&c.layer), c.version);
            if c.newer {
                text.push_str(&v("covers_newer"));
            }
            let style = if c.newer { theme::accent() } else { plain };
            (text.trim_end().to_string(), style)
        }
        None => (String::new(), plain),
    };
    let mut rows = vec![
        (k("name"), p.name.clone(), plain),
        (k("version"), version, style),
        (k("summary"), p.summary.clone(), plain),
        (k("author"), info.author.unwrap_or_default(), plain),
        (
            k("upstream"),
            info.upstream.unwrap_or_default(),
            theme::md_url(),
        ),
        (k("license"), info.license.unwrap_or_default(), plain),
        (k("from"), came.unwrap_or_default(), plain),
        (k("covers"), covers, covers_style),
        (k("installed"), date(info.installed.as_deref()), plain),
        (
            k("installed_size"),
            info.size.map(size).unwrap_or_default(),
            plain,
        ),
        deps(store, k("depends"), &info.depends, true, texts),
        (
            k("required_by"),
            names(store, &info.required_by, texts),
            plain,
        ),
        (k("provides"), provides(&info.provides, texts), plain),
    ];
    // 模型驱动会让供应商自己跑的工具（核心 HT-4）：「包含」下面一个驱动一行，同命令行的确认屏
    rows.extend(hosted_rows(&info.hosted, &v("hosted"), &v("sep")));
    rows.push((k("needs"), info.needs.join(&v("sep")), theme::warn()));
    rows
}

/// 「包含」下面一个驱动一行（名目那一格空着）：「模型驱动 ag 会让供应商自己跑：search_web、read_url_content」。
fn hosted_rows(hosted: &[(String, Vec<String>)], line: &str, sep: &str) -> Vec<Pair> {
    hosted
        .iter()
        .map(|(driver, tools)| {
            let text = line
                .replace("{driver}", driver)
                .replace("{tools}", &tools.join(sep));
            (String::new(), text, Style::new())
        })
        .collect()
}

/// 「依赖」那一行：每一项照名字写（带下限的接「>=版本」），后面括号里接本机的情况（`depends.rs`；2026-12-04 主人选的，同网页）；
/// `mine` 是这个软件自己装着。装着却缺的（没装、版本不够）整行警示色。
fn deps(store: &Store, key: String, raws: &[String], mine: bool, texts: &StoreTexts) -> Pair {
    use crate::settings::pages::store::depends::{State, split};
    let v = |key: &str| StoreTexts::say(&texts.values, key);
    let mut wrong = false;
    let all: Vec<String> = raws
        .iter()
        .map(|raw| {
            let state = store.depend_state(raw, mine);
            wrong |= state.wrong();
            let said = match &state {
                State::Ok => v("dep_ok"),
                State::Install => v("dep_install"),
                State::Missing => v("dep_missing"),
                State::Upgrade { have, to } => {
                    v("dep_upgrade").replace("{have}", have).replace("{to}", to)
                }
                State::Old { have } => v("dep_old")
                    .replace("{have}", have)
                    .replace("{min}", split(raw).min.unwrap_or_default()),
            };
            v("dep_with")
                .replace("{name}", &store.shown_name(raw))
                .replace("{state}", &said)
        })
        .collect();
    let style = if wrong { theme::warn() } else { Style::new() };
    (key, all.join(&v("sep")), style)
}

/// 几个编号照名字写（装着的、软件源里的找得到名字的），用顿号接。
fn names(store: &Store, ids: &[String], texts: &StoreTexts) -> String {
    let all: Vec<String> = ids.iter().map(|id| name_of(store, id)).collect();
    all.join(&StoreTexts::say(&texts.values, "sep"))
}

/// 「包含」：种类的叫法接名字（「技能 forecast、脚本 radar」），没有名字的只写种类。
fn provides(list: &[(String, Vec<String>)], texts: &StoreTexts) -> String {
    let all: Vec<String> = list
        .iter()
        .map(|(kind, names)| {
            let word = texts
                .provides
                .get(kind)
                .cloned()
                .unwrap_or_else(|| kind.clone());
            // 程序只写它是哪一种（「内置功能」「扩展程序」），不写核心的种类词。
            if kind == "program" {
                let known = names.first().and_then(|n| texts.programs.get(n));
                return known.cloned().unwrap_or(word);
            }
            if names.is_empty() {
                word
            } else {
                format!("{word} {}", names.join(" "))
            }
        })
        .collect();
    all.join(&StoreTexts::say(&texts.values, "sep"))
}

/// 时刻只写日期（`2026-10-31T09:00:00Z` 写成 `2026-10-31`）。
fn date(at: Option<&str>) -> String {
    at.map(|t| t.get(..10).unwrap_or(t).to_string())
        .unwrap_or_default()
}

/// 数照千位加逗号（「1,284」）。
pub fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// 问的时候、做的时候。
pub fn flowing(store: &Store, flow: &Flow, texts: &StoreTexts) -> Vec<Line<'static>> {
    let a = |key: &str| StoreTexts::say(&texts.ask, key);
    match flow {
        Flow::Previewing { .. } => vec![Line::styled(
            StoreTexts::say(&texts.status, "previewing"),
            theme::dim(),
        )],
        Flow::Confirm { doing, previews } => {
            let mut out = super::asking::lines(store, doing, previews, texts);
            // 卸的问法是弹窗最下面那排按钮（PK-5），不写「继续？」。
            if !matches!(doing, Doing::Remove(_)) {
                // 还有没批过的能力：问「并批准」（核心 PK-3 上，答「是」就批）。
                let approving = previews.iter().any(approve::asks_approval);
                let go = match doing {
                    Doing::Install(_) if approving => a("go_install_approve"),
                    Doing::Upgrade(_) if approving => a("go_upgrade_approve"),
                    _ => a("go"),
                };
                out.push(Line::default());
                out.push(Line::from(vec![Span::styled(go, theme::accent())]));
            }
            out
        }
        Flow::Running {
            doing, progress, ..
        } => running(store, doing, progress, texts),
    }
}

/// 做的时候：到了哪一段，一个包一行进度条（下载照字节数，核对、装的写满）。
fn running(
    store: &Store,
    doing: &Doing,
    progress: &[Progress],
    texts: &StoreTexts,
) -> Vec<Line<'static>> {
    let a = |key: &str| StoreTexts::say(&texts.ask, key);
    let stage = progress.iter().map(|p| p.stage).max_by_key(|s| match s {
        Stage::Download => 0,
        Stage::Verify => 1,
        Stage::Install => 2,
    });
    let head = match (doing, stage) {
        (_, Some(Stage::Download)) => a("downloading"),
        (_, Some(Stage::Verify)) => a("verifying"),
        _ => a("installing"),
    };
    let mut out = vec![Line::styled(head, theme::dim())];
    let name_w = progress
        .iter()
        .map(|p| name_of(store, &p.package).width())
        .max()
        .unwrap_or(0);
    for p in progress {
        let fraction = match p.stage {
            Stage::Download if p.total > 0 => p.done as f64 / p.total as f64,
            Stage::Download => 0.0,
            _ => 1.0,
        };
        let filled = (fraction.clamp(0.0, 1.0) * 24.0).round() as usize;
        let (block, rule) = crate::sheet::read(|s| (s.marks.block.clone(), s.marks.rule.clone()));
        let name = name_of(store, &p.package);
        let pad = " ".repeat(name_w - name.width());
        out.push(Line::from(vec![
            Span::raw(format!("{name}{pad}  ")),
            Span::styled(block.repeat(filled), theme::accent()),
            Span::styled(rule.repeat(24 - filled), theme::faint()),
            Span::styled(
                format!(" {:>3}%", (fraction * 100.0).round() as u64),
                theme::dim(),
            ),
        ]));
    }
    out
}

/// 编号照名字写：软件源里的、装着的找得到的。
pub(super) fn name_of(store: &Store, id: &str) -> String {
    store.shown_name(id)
}
