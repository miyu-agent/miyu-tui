//! 改预设的窗（`preset_edit.rs`）的测试：从那个文件挪出来（2026-11-28：那里放不下了）。

use serde_json::json;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::{Field, fields};
use crate::features::Row;
use crate::settings::Settings;
use crate::settings::pages::choose::PresetView;
use crate::settings::pages::presets::detail;

#[test]
fn a_tool_switched_back_on_drops_its_key_instead_of_writing_true() {
    // 2026-10-13 验收 T-193：关掉的工具再打开写了 `tools.glob = true`，核心拒「只能写 false」，开不回来。
    let texts = crate::config::Config::builtin().unwrap().text.settings;
    let got = detail(&json!({"preset": "mine", "features": [
        {"id": "files", "name": "文件读写", "on": true, "installed": true, "tools": [
            {"name": "glob", "label": "找文件", "on": false},
            {"name": "grep", "label": "搜内容", "on": true}]}]}));
    let view = |cursor| PresetView {
        id: "mine".into(),
        detail: Some(got.clone()),
        error: None,
        cursor,
        two: Default::default(),
    };
    let key = |code, modifiers| KeyEvent::new(code, modifiers);
    let mut page = Settings::default();
    page.preset_key(view(3), key(KeyCode::Char(' '), KeyModifiers::NONE), &texts);
    let asks = page.take_asks();
    assert_eq!(
        asks[0].2["changes"],
        json!([{"key": "tools.glob", "unset": true}])
    );
    page.preset_key(
        view(0),
        key(KeyCode::Char('a'), KeyModifiers::CONTROL),
        &texts,
    );
    let asks = page.take_asks();
    assert_eq!(
        asks[0].2["changes"],
        json!([{"key": "tools.glob", "unset": true}]),
        "Ctrl+A 全开也一样"
    );
    let mut page = Settings::default();
    page.preset_key(view(4), key(KeyCode::Char(' '), KeyModifiers::NONE), &texts);
    assert_eq!(
        page.take_asks()[0].2["changes"],
        json!([{"key": "tools.grep", "value": false}]),
        "关照旧写 false"
    );
}

#[test]
fn a_refused_save_is_written_in_the_open_window() {
    // 2026-10-13 验收 T-193：被拒的原话写在状态行，被预设的窗挡着只露半句。
    let got = detail(&json!({"preset": "mine", "features": []}));
    let mut page = Settings {
        popup: Some(crate::settings::popup::Popup::Preset(PresetView {
            id: "mine".into(),
            detail: Some(got),
            error: None,
            cursor: 0,
            two: Default::default(),
        })),
        ..Settings::default()
    };
    let refusal = crate::core::Refusal {
        reason: None,
        message: "tools.glob 只能写 false：预设里只能关掉单件工具".into(),
        data: serde_json::Value::Null,
    };
    page.preset_saved(false, Err(refusal));
    let Some(crate::settings::popup::Popup::Preset(view)) = &page.popup else {
        panic!("窗还开着");
    };
    assert!(
        view.error
            .as_deref()
            .is_some_and(|e| e.contains("只能写 false"))
    );
}

#[test]
fn the_description_row_writes_the_presets_summary() {
    // 2026-10-23 项目主人定预设要有描述（核心转来）：名字下面一行，回车开编辑窗，存的是 `preset.summary`。
    use crate::settings::popup::Popup;
    let texts = crate::config::Config::builtin().unwrap().text.settings;
    let got = detail(&json!({"preset": "mine", "name": "我的", "summary": "旧的", "features": []}));
    let view = PresetView {
        id: "mine".into(),
        detail: Some(got),
        error: None,
        cursor: 1,
        two: Default::default(),
    };
    let mut page = Settings::default();
    page.preset_key(
        view.clone(),
        KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE),
        &texts,
    );
    // 开多行编辑窗（2026-10-26 项目主人：一行不够）；写两行，`Esc` 收起时写进这个预设。
    let Some(Popup::Sheet(mut edit)) = page.popup.take() else {
        panic!("开多行编辑窗");
    };
    assert_eq!(edit.sheet.text(), "旧的");
    edit.sheet.replace("写代码用\n第二行");
    page.sheet_key(
        edit,
        KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE),
        &texts,
    );
    assert_eq!(
        page.take_asks()[0].2["changes"],
        json!([{"key": "preset.summary", "value": "写代码用\n第二行"}])
    );
    assert!(
        matches!(&page.popup, Some(Popup::Preset(v)) if v.id == view.id),
        "回到预设的窗"
    );
}

#[test]
fn the_window_lists_the_name_then_features_and_their_tools() {
    let got = detail(&json!({"preset": "mine", "features": [
        {"id": "files", "name": "文件读写", "on": true, "installed": true, "tools": [
            {"name": "glob", "label": "找文件", "on": true},
            {"name": "grep", "label": "搜内容", "on": true}]},
        {"id": "goal", "name": "长期目标", "on": true, "installed": false, "tools": []},
        {"id": "commands", "name": "运行命令", "on": false, "installed": true,
         "tools": [{"name": "shell", "label": "执行命令", "on": false}]}]}));
    assert_eq!(
        fields(&got, true),
        [
            Field::Name,
            Field::Summary,
            Field::Row(Row::Feature(0)),
            Field::Row(Row::Tool(0, 0)),
            Field::Row(Row::Tool(0, 1)),
            Field::Row(Row::Feature(2))
        ],
        "没装的切不了，光标不停；只有一件工具的只有功能那一行"
    );
}

#[test]
fn a_fixed_preset_only_looks_and_says_it_cannot_be_changed() {
    // 2026-11-28 项目主人：全部功能、无功能不允许修改（核心给 `fixed`）。编辑键一律不发给核心，状态行说一句；移动照常。
    let texts = crate::config::Config::builtin().unwrap().text.settings;
    let got = detail(
        &json!({"preset": "none", "name": "无功能", "fixed": true, "features": [
        {"id": "files", "name": "文件读写", "on": false, "installed": true, "tools": [
            {"name": "glob", "label": "找文件", "on": false},
            {"name": "grep", "label": "搜内容", "on": false}]}]}),
    );
    assert!(got.fixed);
    let view = |cursor| PresetView {
        id: "none".into(),
        detail: Some(got.clone()),
        error: None,
        cursor,
        two: Default::default(),
    };
    let key = |code, modifiers| KeyEvent::new(code, modifiers);
    for (code, modifiers) in [
        (KeyCode::Char(' '), KeyModifiers::NONE),
        (KeyCode::Tab, KeyModifiers::NONE),
        (KeyCode::Enter, KeyModifiers::NONE),
        (KeyCode::Char('a'), KeyModifiers::CONTROL),
        (KeyCode::Char('d'), KeyModifiers::NONE),
    ] {
        for cursor in [0, 3] {
            let mut page = Settings::default();
            page.preset_key(view(cursor), key(code, modifiers), &texts);
            assert!(
                page.take_asks().is_empty(),
                "{code:?} 在第 {cursor} 行不发给核心"
            );
            assert_eq!(
                page.status.as_ref().map(|(text, _)| text.as_str()),
                Some(texts.more.preset_edit.fixed.as_str())
            );
            assert!(page.popup.is_some(), "窗还开着");
        }
    }
    // 移动照常：往下走一行
    let mut page = Settings::default();
    page.preset_key(view(0), key(KeyCode::Down, KeyModifiers::NONE), &texts);
    let Some(crate::settings::popup::Popup::Preset(moved)) = &page.popup else {
        panic!("窗还开着");
    };
    assert_eq!(moved.cursor, 1);
    assert!(page.status.is_none());
}
