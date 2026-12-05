//! `/model` 里固定的三个池写给人看的名字（2026-10-26 项目主人：旗舰、日常、轻量，`pools.rs`；2026-11-09 改成 `@旗舰池`）。

use super::app;
use crate::core::{Choice, ChoiceState};

fn choice(reference: &str) -> Choice {
    Choice {
        reference: reference.into(),
        name: reference.into(),
        detail: "pin · 2".into(),
        state: ChoiceState::Ok,
    }
}

#[test]
fn the_fixed_pools_show_their_names_with_an_at() {
    let (mut app, _sent) = app();
    app.boxes.model_list = Some(crate::model_list::ModelList::default());
    app.models_listed(vec![choice("@flagship"), choice("@duo"), choice("dev/m1")]);
    let all = &app.boxes.model_list.as_ref().unwrap().all;
    assert_eq!(all[0].name, "@旗舰池");
    assert_eq!(
        all[0].detail, "flagship · pin · 2",
        "编号不带 @ 接在暗色那一截前面（发版前 check 10 验收）"
    );
    assert_eq!(all[1].detail, "pin · 2", "人建的池名字就是编号，不再接");
    assert_eq!(all[0].reference, "@flagship", "交给核心的照旧");
    assert_eq!(all[1].name, "@duo", "人建的池照旧");
    assert_eq!(all[2].name, "dev/m1");
}

/// 用的是模型池：`/effort` 当场提示一句，不开框（2026-10-30 项目主人报：先闪一下大框才关）。
#[test]
fn effort_on_a_pool_hints_at_once_without_opening_the_box() {
    let (mut app, _sent) = app();
    app.link.default_chat = Some("@duo".into());
    app.open_effort(None);
    assert!(app.boxes.panel.is_none(), "不开框");
    let note = app.typing.notice.as_ref().map(|n| n.text.as_str());
    assert_eq!(note, Some(app.config.text.effort.need_model.as_str()));
}
