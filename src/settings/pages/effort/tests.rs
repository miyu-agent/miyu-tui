//! 软件包的思考强度项（`type: "effort"`，核心 PC-5）：`Enter` 开下拉，第一行跟随模型、后面是它跟着的那一项选的模型的档位。

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use serde_json::{Value, json};

use crate::config::Config;
use crate::settings::popup::Popup;
use crate::settings::{Settings, Texts};

fn texts() -> Texts {
    Config::builtin().unwrap().text.settings
}

/// 两个模型、一个池：alpha 三档，beta 两档；`dev/gamma` 不在列表里。
fn model_list() -> Value {
    let model = |name: &str, levels: Value| {
        json!({"model": name, "ref": format!("dev/{name}"), "facts": {
            "reasoning": {"value": levels, "from": "catalog"},
            "effort": {"value": null, "from": "default", "key": format!("providers.dev.models.{name}.effort")}}})
    };
    json!({"uses": {"chat": "dev/alpha"},
        "pools": [{"name": "duo", "strategy": "pin", "models": ["dev/alpha", "dev/beta"]}],
        "providers": [{"id": "dev", "models": [
            model("alpha", json!(["off", "low", "high"])),
            model("beta", json!(["minimal", "max"]))]}]})
}

/// 判断包的两项：选模型的（`model_default` 是它的默认）、跟着它的思考强度。
fn schema(model_default: Value) -> Value {
    json!({"pages": [{"id": "packages", "name": "软件包"}],
        "groups": [{"id": "judge", "name": "判断", "page": "packages"}],
        "items": [
            {"key": "judge.model", "type": "reference", "control": "text", "layers": ["system"],
             "name": "判断用的模型", "page": "packages", "group": "judge", "package": "judge",
             "default": model_default},
            {"key": "judge.effort", "type": "effort", "control": "text", "model": "judge.model",
             "layers": ["system"], "name": "思考强度", "page": "packages", "group": "judge",
             "package": "judge"}]})
}

/// 开着配置页：系统配置里写着 `written` 这几项。
fn opened(written: &[(&str, &str)], model_default: Value) -> Settings {
    opened_with(written, schema(model_default))
}

/// 同 [`opened`]，清单照给的。
fn opened_with(written: &[(&str, &str)], schema: Value) -> Settings {
    let mut items = serde_json::Map::new();
    for (key, value) in written {
        let origin = json!({"layer": "system", "line": 1});
        items.insert(
            (*key).to_string(),
            json!({"value": value, "origin": origin, "layers": [
                {"origin": origin, "value": value, "used": true}]}),
        );
    }
    let mut page = Settings::open(false, true);
    for (tag, method, _) in page.take_asks() {
        let got = match method {
            "model.list" => model_list(),
            "config.get" => json!({ "items": items }),
            "config.schema" => schema.clone(),
            _ => json!({}),
        };
        page.answer(tag, Ok(got), &texts());
    }
    page
}

/// 在思考强度那一项上按 `Enter`：交回选择窗的一行行（名字）和停在第几行。
fn levels(page: &mut Settings) -> (Vec<String>, usize) {
    page.popup = None;
    page.change("packages/judge", 1, &texts());
    let Some(Popup::Choose(choose)) = &page.popup else {
        panic!("开下拉，不开文字框：{:?}", page.popup);
    };
    assert_eq!(
        (choose.key.as_str(), choose.title.as_str()),
        ("judge.effort", "思考强度")
    );
    let rows = choose.choices.iter().map(|c| c.label.clone()).collect();
    (rows, choose.sel)
}

fn press(page: &mut Settings, code: KeyCode) {
    page.key(KeyEvent::new(code, KeyModifiers::NONE), &texts());
}

/// 选好以后发出去的那一条改动。
fn saved(page: &mut Settings) -> Value {
    let asks = page.take_asks();
    let set = asks
        .iter()
        .find(|(_, method, _)| *method == "config.set")
        .unwrap_or_else(|| panic!("存了：{asks:?}"));
    set.2["changes"][0].clone()
}

#[test]
fn the_effort_item_is_a_dropdown_of_the_picked_models_levels() {
    let mut page = opened(&[("judge.model", "dev/alpha")], Value::Null);
    let follow = texts().more.effort_follow;
    let (rows, sel) = levels(&mut page);
    assert_eq!(rows, [follow.as_str(), "off", "low", "high"]);
    assert_eq!(sel, 0, "没设停在「跟随模型的设置」");
    // 选了一档：存档位原样的字。
    press(&mut page, KeyCode::Char('j'));
    press(&mut page, KeyCode::Char('j'));
    press(&mut page, KeyCode::Char('j'));
    press(&mut page, KeyCode::Enter);
    let change = saved(&mut page);
    assert_eq!(change["key"], "judge.effort");
    assert_eq!(change["value"], "high");
}

#[test]
fn following_the_model_unsets_the_item() {
    let mut page = opened(
        &[("judge.model", "dev/alpha"), ("judge.effort", "low")],
        Value::Null,
    );
    let (_, sel) = levels(&mut page);
    assert_eq!(sel, 2, "停在存着的那一档");
    press(&mut page, KeyCode::Char('k'));
    press(&mut page, KeyCode::Char('k'));
    press(&mut page, KeyCode::Enter);
    let change = saved(&mut page);
    assert_eq!(change["key"], "judge.effort");
    assert_eq!(change["unset"], true, "选第一行去掉这一项：{change}");
}

#[test]
fn the_levels_follow_the_model_changed_on_the_same_page() {
    let mut page = opened(&[("judge.model", "dev/alpha")], Value::Null);
    let follow = texts().more.effort_follow;
    page.write_setting("judge.model", json!("dev/beta"), &texts());
    let asks = page.take_asks();
    let (tag, ..) = asks
        .iter()
        .find(|(_, method, _)| *method == "config.set")
        .expect("存了模型");
    // 还在存着：照草稿里的。
    assert_eq!(levels(&mut page).0, [follow.as_str(), "minimal", "max"]);
    // 存成了、重读还没回来：照存成的。
    page.answer(*tag, Ok(json!({})), &texts());
    assert_eq!(levels(&mut page).0, [follow.as_str(), "minimal", "max"]);
    // 去掉了模型（也没有默认）：只剩第一行。
    page.write_setting("judge.model", Value::Null, &texts());
    assert_eq!(levels(&mut page).0, [follow.as_str()]);
}

#[test]
fn an_unset_model_uses_its_default_and_a_pool_or_nothing_leaves_only_follow() {
    let follow = texts().more.effort_follow;
    let mut page = opened(&[], json!("dev/beta"));
    assert_eq!(
        levels(&mut page).0,
        [follow.as_str(), "minimal", "max"],
        "没设照它的默认"
    );
    let mut page = opened(&[], Value::Null);
    assert_eq!(levels(&mut page).0, [follow.as_str()], "也没有默认");
    // 池同对话里的思考强度：没有固定的模型，不给档位。
    let mut page = opened(&[("judge.model", "@duo")], Value::Null);
    assert_eq!(levels(&mut page).0, [follow.as_str()]);
    let mut page = opened(&[("judge.model", "dev/gamma")], Value::Null);
    assert_eq!(levels(&mut page).0, [follow.as_str()], "列表里没有的模型");
}

#[test]
fn a_stored_level_the_model_lacks_stays_as_a_row() {
    let mut page = opened(
        &[("judge.model", "dev/alpha"), ("judge.effort", "ultra")],
        Value::Null,
    );
    let follow = texts().more.effort_follow;
    let (rows, sel) = levels(&mut page);
    assert_eq!(rows, [follow.as_str(), "off", "low", "high", "ultra"]);
    assert_eq!(sel, 4, "停在存着的那一行");
}

#[test]
fn an_unset_effort_row_reads_follow_the_model() {
    let page = opened(&[("judge.model", "dev/alpha")], Value::Null);
    let texts = texts();
    let schema = page.more.schema.as_ref().unwrap();
    let item = schema
        .items
        .iter()
        .find(|i| i.key == "judge.effort")
        .unwrap();
    assert_eq!(
        crate::settings::pages::shown(item, &Value::Null, None, &texts.more),
        texts.more.effort_follow
    );
    assert_eq!(
        crate::settings::pages::shown(item, &json!("high"), None, &texts.more),
        "high"
    );
}

#[test]
fn an_effort_item_with_its_own_default_says_default_not_follow() {
    // 清单给这一项写了 default（核心 PC-5 允许，直播包写的 off）：去掉这一项以后用的是这个默认，不是跟随模型，第一行照它写
    // （2026-12-17 直播线实测）。
    let mut with_default = schema(Value::Null);
    with_default["items"][1]["default"] = json!("off");
    let mut page = opened_with(&[("judge.model", "dev/beta")], with_default);
    let (rows, sel) = levels(&mut page);
    let want = texts().more.effort_default.replace("{value}", "off");
    assert_eq!(
        rows,
        [want.as_str(), "minimal", "max"],
        "默认值不当成存着的值多列"
    );
    assert_eq!(sel, 0, "没写的停在第一行");
}
