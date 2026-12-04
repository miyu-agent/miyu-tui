//! 依赖的拆法、版本比较、本机的情况、被依赖（2026-12-04 主人选的，同网页）。

use super::{State, below, split};
use crate::settings::pages::store::read::{Local, Remote};
use crate::settings::pages::store::{Listing, Store};

fn store() -> Store {
    let remote = |id: &str, version: &str, installed: Option<&str>, depends: &[&str]| Remote {
        id: id.into(),
        name: format!("名字-{id}"),
        version: version.into(),
        installed: installed.map(str::to_string),
        depends: depends.iter().map(|d| (*d).to_string()).collect(),
        ..Remote::default()
    };
    Store {
        source: Listing::Got(vec![
            remote("voice", "0.1.4", None, &["say", "input>=0.2.0"]),
            remote("say", "0.1.4", Some("0.1.4"), &[]),
            remote("input", "0.2.1", Some("0.1.0"), &[]),
            remote("other", "1.0.0", None, &["say>=0.1.0"]),
        ]),
        local: Some(vec![Local {
            id: "say".into(),
            name: "名字-say".into(),
            version: "0.1.4".into(),
            on: true,
            ..Local::default()
        }]),
        ..Store::default()
    }
}

#[test]
fn a_depend_splits_into_its_id_and_floor_and_versions_compare_by_number() {
    assert_eq!(split("input>=0.2.0").id, "input");
    assert_eq!(split("input>=0.2.0").min, Some("0.2.0"));
    assert_eq!(split(" say ").min, None);
    assert!(below("0.1.9", "0.1.10"), "照数字一段段比");
    assert!(!below("0.2.0", "0.2.0"));
    assert!(!below("1.0", "0.9.9"));
}

#[test]
fn each_depend_says_how_it_stands_on_this_machine() {
    let s = store();
    assert_eq!(s.depend_state("say", false), State::Ok);
    assert_eq!(s.depend_state("gone", false), State::Install);
    assert_eq!(
        s.depend_state("input>=0.2.0", false),
        State::Upgrade {
            have: "0.1.0".into(),
            to: "0.2.1".into()
        }
    );
    assert_eq!(
        s.depend_state("input>=0.1.0", false),
        State::Ok,
        "够下限的不升"
    );
    assert_eq!(
        s.depend_state("gone", true),
        State::Missing,
        "自己装着、依赖没装：缺"
    );
    assert_eq!(
        s.depend_state("input>=0.2.0", true),
        State::Old {
            have: "0.1.0".into()
        }
    );
}

#[test]
fn names_carry_the_floor_and_required_by_looks_the_other_way() {
    let s = store();
    assert_eq!(s.shown_name("input>=0.2.0"), "名字-input >=0.2.0");
    assert_eq!(s.shown_name("nowhere"), "nowhere");
    assert_eq!(s.required_by("say"), ["voice", "other"]);
    assert!(s.required_by("voice").is_empty());
}

#[test]
fn a_missing_dependency_refusal_names_what_is_missing() {
    use crate::core::Refusal;
    let s = store();
    let words = crate::config::Config::builtin()
        .unwrap()
        .text
        .settings
        .more
        .store;
    let refusal = |reason: &str, data: serde_json::Value| Refusal {
        reason: Some(reason.into()),
        message: "缺少依赖的软件包。".into(),
        data,
    };
    let got = s.refused(
        &refusal(
            "depends_missing",
            serde_json::json!({"missing": ["say", "input>=0.2.0"]}),
        ),
        &words,
    );
    assert_eq!(got, "缺少依赖：名字-say、名字-input >=0.2.0");
    assert_eq!(
        s.refused(&refusal("depends_missing", serde_json::json!({})), &words),
        "缺少依赖的软件包。",
        "没写缺哪几个的照原话"
    );
    assert_eq!(
        s.refused(&refusal("download_failed", serde_json::json!({})), &words),
        "缺少依赖的软件包。",
        "别的原因照原话"
    );
}
