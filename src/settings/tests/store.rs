//! 「软件包」三页（「配置页」第 43c 条）：先看一眼再问、`y` 才做，装几个一个个来，做完写状态行、重读；开扩展要批能力的再问；
//! `Esc` 先清筛的字、再清勾选、再回主菜单。

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use serde_json::{Value, json};

use super::texts;
use crate::core::{Progress, Refusal, Stage};
use crate::settings::pages::Section;
use crate::settings::pages::store::{Flow, Listing, Local, Remote, Tab};
use crate::settings::{Settings, Tone};

fn remote(id: &str, version: &str, installed: Option<&str>) -> Remote {
    Remote {
        id: id.into(),
        name: format!("名字{id}"),
        version: version.into(),
        installed: installed.map(str::to_string),
        ..Remote::default()
    }
}

/// 进了「软件包」：软件源三个包（`b` 装着同一版），装着两个（`im` 能升级、`memes` 没设置项）。
fn opened() -> Settings {
    let mut page = Settings {
        on_menu: false,
        ..Settings::default()
    };
    page.more.section = Some(Section::Store);
    let store = &mut page.more.store;
    store.source = Listing::Got(vec![
        remote("a", "1.0.0", None),
        remote("b", "2.0.0", Some("2.0.0")),
        remote("c", "0.1.0", None),
    ]);
    let local = |id: &str, on: bool| Local {
        id: id.into(),
        name: format!("名字{id}"),
        version: "0.8.4".into(),
        on,
        ..Local::default()
    };
    store.local = Some(vec![local("im", true), local("memes", false)]);
    store.upgrades.insert("im".into(), "0.9.0".into());
    page
}

fn press(page: &mut Settings, code: KeyCode) {
    page.key(KeyEvent::new(code, KeyModifiers::NONE), &texts());
}

/// 发出去的请求：方法、参数（不要详情的）。
fn sent(page: &mut Settings) -> Vec<(u64, &'static str, Value)> {
    page.take_asks()
        .into_iter()
        .filter(|(_, m, _)| *m != "package.info")
        .collect()
}

fn status(page: &Settings) -> Option<(String, Tone)> {
    page.status.clone()
}

#[test]
fn picked_packages_are_previewed_asked_and_installed_one_by_one() {
    let mut page = opened();
    press(&mut page, KeyCode::Char(' '));
    press(&mut page, KeyCode::Down);
    press(&mut page, KeyCode::Char(' '));
    let picked: Vec<&str> = page.more.store.picked.iter().map(String::as_str).collect();
    assert_eq!(picked, ["a", "c"], "空格勾选、挪到下一行");
    sent(&mut page);
    press(&mut page, KeyCode::Enter);
    let previews = sent(&mut page);
    assert_eq!(previews.len(), 2, "勾了的一个个看一眼：{previews:?}");
    assert!(
        previews
            .iter()
            .all(|(_, m, p)| *m == "package.install" && p["preview"] == true)
    );
    for (tag, _, params) in previews {
        let got = json!({"package": params["source"], "version": "1.0.0", "download": 1024});
        page.answer(tag, Ok(got), &texts());
    }
    assert!(
        matches!(page.more.store.flow, Some(Flow::Confirm { .. })),
        "都回来了才问"
    );
    press(&mut page, KeyCode::Char('j'));
    assert!(
        matches!(page.more.store.flow, Some(Flow::Confirm { .. })),
        "问的时候别的键不收"
    );
    press(&mut page, KeyCode::Char('y'));
    assert!(
        matches!(page.more.store.flow, Some(Flow::Confirm { .. })),
        "预览块没画出来过（没看完）的不批（发布前第五批审查 T5-1）"
    );
    page.more.store.ask = read_through(5);
    press(&mut page, KeyCode::Char('y'));
    let first = sent(&mut page);
    assert_eq!(first.len(), 1, "一次只装一个");
    assert_eq!(first[0].2, json!({"source": "a"}));
    page.store_progress(&Progress {
        package: "a".into(),
        stage: Stage::Download,
        done: 1,
        total: 2,
    });
    let Some(Flow::Running { progress, .. }) = &page.more.store.flow else {
        panic!("在装");
    };
    assert_eq!(progress.len(), 1, "进度记在正在装的上");
    page.answer(first[0].0, Ok(json!({"package": "a"})), &texts());
    let second = sent(&mut page);
    assert_eq!(second[0].2, json!({"source": "c"}));
    page.answer(second[0].0, Ok(json!({"package": "c"})), &texts());
    assert_eq!(
        status(&page),
        Some(("已安装 名字a、名字c".into(), Tone::Good))
    );
    assert!(page.more.store.picked.is_empty(), "装好了清掉勾选");
    let reload: Vec<&str> = sent(&mut page).iter().map(|(_, m, _)| *m).collect();
    assert_eq!(
        reload,
        [
            "package.list",
            "config.schema",
            "package.upgrades",
            "package.search"
        ],
        "做完重读"
    );
}

#[test]
fn installing_what_is_already_there_or_blocked_does_not_ask() {
    let mut page = opened();
    press(&mut page, KeyCode::Down);
    sent(&mut page);
    press(&mut page, KeyCode::Enter);
    assert!(sent(&mut page).is_empty());
    assert_eq!(status(&page), Some(("名字b 已是最新".into(), Tone::Note)));
    if let Listing::Got(list) = &mut page.more.store.source {
        list[0].blocked = Some("作者被盗号".into());
    }
    press(&mut page, KeyCode::Up);
    sent(&mut page);
    press(&mut page, KeyCode::Enter);
    assert!(sent(&mut page).is_empty());
    assert_eq!(
        status(&page),
        Some(("已拉黑：作者被盗号".into(), Tone::Bad))
    );
}

#[test]
fn removing_asks_first_and_no_does_nothing() {
    let mut page = opened();
    page.more.store.tab = Tab::Installed;
    press(&mut page, KeyCode::Char('d'));
    let preview = sent(&mut page);
    assert_eq!(preview[0].1, "package.remove");
    assert_eq!(preview[0].2, json!({"package": "im", "preview": true}));
    let got = json!({"package": "im", "version": "0.8.4", "settings": ["im.token"], "state": true});
    page.answer(preview[0].0, Ok(got), &texts());
    press(&mut page, KeyCode::Esc);
    assert_eq!(page.more.store.flow, None);
    assert_eq!(status(&page), Some(("已取消".into(), Tone::Note)));
    assert!(sent(&mut page).is_empty(), "不卸");
}

/// 卸完写名字，不写编号：核心（PK-9 起）装卸在后台答，软件包变了的推送比回应先到时，列表先重读、卸掉的那个已经不在里面了
/// （2026-12-01 换钉核心 911274bcc 时测出来，伪终端测试「已卸载 Weather」偶尔等不到，屏幕上写的是编号）。
#[test]
fn a_removed_package_is_named_even_if_the_list_reloaded_first() {
    let mut page = opened();
    page.more.store.tab = Tab::Installed;
    press(&mut page, KeyCode::Char('d'));
    let preview = sent(&mut page);
    let got = json!({"package": "im", "version": "0.8.4"});
    page.answer(preview[0].0, Ok(got), &texts());
    page.more.store.ask = read_through(5);
    // 卸的问法是按钮（PK-5），光标在「卸载」上，回车就卸
    press(&mut page, KeyCode::Enter);
    let remove = sent(&mut page);
    assert_eq!(remove[0].2, json!({"package": "im"}));
    // 回应还没到，推送先来了：列表重读，`im` 没了
    page.more.store.local = page
        .more
        .store
        .local
        .take()
        .map(|list| list.into_iter().filter(|p| p.id != "im").collect());
    page.answer(remove[0].0, Ok(json!({"package": "im"})), &texts());
    assert_eq!(status(&page), Some(("已卸载 名字im".into(), Tone::Good)));
}

#[test]
fn turning_on_an_extension_that_needs_approval_asks_then_approves() {
    let mut page = opened();
    page.more.store.tab = Tab::Installed;
    page.more.store.go(1);
    press(&mut page, KeyCode::Char(' '));
    let on = sent(&mut page);
    assert_eq!(
        (on[0].1, &on[0].2),
        ("package.enable", &json!({"package": "memes"}))
    );
    let refusal = Refusal {
        reason: Some("needs_approval".into()),
        message: "needs approval".into(),
        data: json!({"capabilities": ["net.fetch"]}),
    };
    page.answer(on[0].0, Err(refusal), &texts());
    assert!(matches!(page.more.store.flow, Some(Flow::Confirm { .. })));
    page.more.store.ask = read_through(3);
    press(&mut page, KeyCode::Enter);
    let approve = sent(&mut page);
    assert_eq!(
        approve[0].2,
        json!({"package": "memes", "approve": ["net.fetch"]})
    );
    page.answer(approve[0].0, Ok(json!({})), &texts());
    assert_eq!(status(&page), Some(("名字memes 已打开".into(), Tone::Good)));
}

/// 卸掉的系统安装、只带技能的包没有开关（`enable` 回 `not_switchable`）：空格照编号装回（核心 SD-1补），状态行照旧说打开了。
#[test]
fn space_on_a_removed_package_restores_it() {
    let mut page = opened();
    page.more.store.tab = Tab::Installed;
    if let Some(local) = &mut page.more.store.local {
        local[0].on = false;
        local[0].removed = true;
    }
    sent(&mut page);
    press(&mut page, KeyCode::Char(' '));
    let asked = sent(&mut page);
    assert_eq!(
        (asked[0].1, &asked[0].2),
        ("package.install", &json!({"package": "im"}))
    );
    page.answer(asked[0].0, Ok(json!({"package": "im"})), &texts());
    assert_eq!(status(&page), Some(("名字im 已打开".into(), Tone::Good)));
}

#[test]
fn upgrading_one_needs_an_update_and_all_upgrades_everything() {
    let mut page = opened();
    page.more.store.tab = Tab::Installed;
    page.more.store.go(1);
    press(&mut page, KeyCode::Char('u'));
    assert_eq!(
        status(&page),
        Some(("名字memes 已是最新".into(), Tone::Note))
    );
    sent(&mut page);
    press(&mut page, KeyCode::Char('U'));
    let preview = sent(&mut page);
    assert_eq!(preview[0].2, json!({"preview": true}), "全部升级不写编号");
    let got =
        json!({"upgrades": [{"package": "im", "from": "0.8.4", "to": "0.9.0"}], "download": 9});
    page.answer(preview[0].0, Ok(got), &texts());
    page.more.store.ask = read_through(4);
    press(&mut page, KeyCode::Char('y'));
    let real = sent(&mut page);
    assert_eq!(real[0].2, json!({"preview": false}));
    let done = json!({"upgraded": [{"package": "im", "from": "0.8.4", "to": "0.9.0"}]});
    page.answer(real[0].0, Ok(done), &texts());
    assert_eq!(status(&page), Some(("已升级 名字im".into(), Tone::Good)));
}

/// 发布前第五批审查 T5-1：预览块放不下的，没滚到最后一行之前 `y`、`Enter` 不批，状态行说下面还有几行；滚到底了才批。
#[test]
fn an_unread_confirmation_scrolls_before_it_approves() {
    let mut page = opened();
    page.more.store.flow = Some(Flow::Confirm {
        doing: crate::settings::pages::store::flow::Doing::Enable("memes".into(), vec!["a".into()]),
        previews: Vec::new(),
    });
    page.more.store.ask = crate::settings::pages::store::AskView {
        top: 0,
        rows: 10,
        room: 4,
    };
    for key in [KeyCode::Char('y'), KeyCode::Enter] {
        press(&mut page, key);
        assert!(sent(&mut page).is_empty(), "没看完不批");
        assert_eq!(status(&page), Some(("还有 6 行未查看".into(), Tone::Note)));
    }
    press(&mut page, KeyCode::PageDown);
    press(&mut page, KeyCode::Char('j'));
    press(&mut page, KeyCode::Char('j'));
    assert_eq!(page.more.store.ask.top, 6, "滚到最后一窗");
    press(&mut page, KeyCode::Char('y'));
    let approve = sent(&mut page);
    assert_eq!(approve[0].2, json!({"package": "memes", "approve": ["a"]}));
}

#[test]
fn escape_clears_the_filter_then_the_picks_then_goes_back() {
    let mut page = opened();
    press(&mut page, KeyCode::Char(' '));
    press(&mut page, KeyCode::Char('/'));
    press(&mut page, KeyCode::Char('c'));
    press(&mut page, KeyCode::Enter);
    assert_eq!(page.more.store.rows().len(), 1, "筛出来的留着");
    press(&mut page, KeyCode::Esc);
    assert_eq!(page.more.store.query, "");
    assert_eq!(page.more.store.picked.len(), 1);
    press(&mut page, KeyCode::Esc);
    assert!(page.more.store.picked.is_empty());
    assert_eq!(page.more.section, Some(Section::Store));
    press(&mut page, KeyCode::Esc);
    assert!(
        page.on_menu && page.more.section.is_none(),
        "都没有了才回主菜单"
    );
}

#[test]
fn backspace_on_an_empty_filter_stays_in_the_search() {
    // 发版前 check 50（2026-11-12 项目主人）：删光了再退格不退出搜索，只有 Esc 退出。
    let mut page = opened();
    press(&mut page, KeyCode::Char('/'));
    press(&mut page, KeyCode::Char('c'));
    press(&mut page, KeyCode::Backspace);
    press(&mut page, KeyCode::Backspace);
    assert!(page.more.store.typing, "删光了再退格还在打筛的字");
    press(&mut page, KeyCode::Esc);
    assert!(!page.more.store.typing);
}

#[test]
fn a_package_without_settings_says_so_instead_of_an_empty_page() {
    let mut page = opened();
    page.more.store.tab = Tab::Installed;
    press(&mut page, KeyCode::Enter);
    assert_eq!(
        status(&page),
        Some(("这个软件包没有设置项".into(), Tone::Note))
    );
    assert_eq!(page.more.section, Some(Section::Store));
}

mod approve;
mod remove;
mod search;
mod sync;

/// 预览块画过一帧、`rows` 行一窗放得下（看完了）。
fn read_through(rows: usize) -> crate::settings::pages::store::AskView {
    crate::settings::pages::store::AskView {
        top: 0,
        rows,
        room: rows,
    }
}

/// 「下载软件」筛的字照核心搜（`package.search {query}`，核心 PK-10）：核心各种语言、来源仓库都认，照它给的先后列；字变了的回应不要
/// （2026-12-02 主人：搜 voice 搜不到「朗读」——中文名、中文说明里都没有 voice）。
#[test]
fn the_source_filter_asks_the_core_and_lists_what_it_found() {
    let mut page = opened();
    sent(&mut page);
    press(&mut page, KeyCode::Char('/'));
    for c in "voice".chars() {
        press(&mut page, KeyCode::Char(c));
    }
    let asks = sent(&mut page);
    let searches: Vec<&Value> = asks
        .iter()
        .filter(|(_, m, _)| *m == "package.search")
        .map(|(_, _, p)| p)
        .collect();
    assert_eq!(
        searches.last().copied(),
        Some(&json!({"query": "voice"})),
        "每改一个字问一次：{searches:?}"
    );
    assert!(
        page.more.store.rows().is_empty(),
        "回来以前照当前语言的字筛：一个都没有"
    );
    // 前几个字的回应晚到：字变了的不要
    let tag = |query: &str| {
        asks.iter()
            .find(|(_, m, p)| *m == "package.search" && p["query"] == query)
            .map(|(t, _, _)| *t)
            .expect("问过")
    };
    page.answer(
        tag("voic"),
        Ok(json!({"packages": [{"package": "x", "name": "不要"}]})),
        &texts(),
    );
    assert!(page.more.store.rows().is_empty());
    let found = json!({"packages": [
        {"package": "say", "name": "朗读", "version": "0.1.0", "summary": "把回答念出来"},
        {"package": "voice-input", "name": "语音输入", "version": "0.2.0"},
    ]});
    page.answer(tag("voice"), Ok(found), &texts());
    let ids: Vec<String> = page
        .more
        .store
        .rows()
        .iter()
        .map(|r| r.id().to_string())
        .collect();
    assert_eq!(ids, ["say", "voice-input"], "照核心给的先后，不再照字筛");
}
