//! 运行状态行的词库归核心（蓝图「运行状态行和排队的消息」第 1 条，2026-12-12 主人定）：连上时要 `status.words`，回应、
//! 推来的 `status.words.changed` 整份换上；旧核心不认的词那一格空着；换语言不自己重算词。

use serde_json::json;

use super::super::test_support::app;
use crate::core::{Command, HeadConfig, Refusal, Update};

fn head() -> HeadConfig {
    HeadConfig {
        language: "auto".into(),
        currency: "USD".into(),
        persona: None,
        preset: None,
    }
}

/// 连上（读到头要的配置）以后发出去的那条 `status.words` 的编号。
fn asked(sent: &mut tokio::sync::mpsc::UnboundedReceiver<Command>) -> Option<u64> {
    let mut tag = None;
    while let Ok(command) = sent.try_recv() {
        if let Command::Ask { tag: t, method, .. } = command
            && method == "status.words"
        {
            tag = Some(t);
        }
    }
    tag
}

fn words(list: &[&str]) -> serde_json::Value {
    json!({"language": "zh", "dwell_ms": [12000, 20000], "quiet_ms": 2000, "idle_ms": [30000, 45000],
           "tiers": [{"after": 0, "words": list}]})
}

#[test]
fn the_words_are_asked_for_on_connect_and_replaced_by_the_push() {
    let (mut app, mut sent) = app();
    assert!(app.config.pulse.tiers.is_empty(), "没连上时一个词都没有");
    app.core(Update::HeadConfig(head()));
    let tag = asked(&mut sent).expect("连上就要词库");
    app.core(Update::Answer {
        tag,
        result: Ok(words(&["深度求索", "思考中"])),
    });
    assert_eq!(app.config.pulse.tiers[0].words, ["深度求索", "思考中"]);
    // 改了自定义词、换了语言：核心推整份，照它换。
    let pushed = crate::pulse::Words::read(&words(&["Pondering"])).unwrap();
    app.core(Update::StatusWords(pushed));
    assert_eq!(app.config.pulse.tiers[0].words, ["Pondering"]);
}

#[test]
fn an_old_core_that_does_not_know_the_method_leaves_the_words_empty() {
    let (mut app, mut sent) = app();
    app.core(Update::HeadConfig(head()));
    let tag = asked(&mut sent).expect("连上就要词库");
    app.core(Update::Answer {
        tag,
        result: Err(Refusal {
            reason: Some("unknown_method".into()),
            message: "unknown method".into(),
            data: serde_json::Value::Null,
        }),
    });
    assert!(app.config.pulse.tiers.is_empty());
    assert!(app.typing.notice.is_none(), "不弹提示");
}
