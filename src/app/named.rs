//! 带名字直接切的命令（照 LiteMiyu PK-3）：`/persona 名字`、`/preset 名字` 认得出唯一一个能用的直接切（同 `Enter` 设默认），
//! 认不出时照常开框；`/new 预设` 开新会话并用那个预设（不动全局默认）。

use super::App;
use super::defaults::ARGUMENT_SETS_DEFAULT;
use super::new_session::{Kind, QueuedPick};
use crate::core::Persona;
use crate::pick_box::usable;

impl App {
    /// `/persona [名字]`、`/preset [名字]`：带名字且认得出唯一一个能用的直接切，否则开框。
    pub(super) fn pick_command(&mut self, kind: Kind, word: Option<&str>) {
        let opened = !self.not_opened();
        if opened && self.talk.transcript.running.is_some() {
            let note = self.config.text.persona_box.busy.clone();
            self.hint(note, false);
            return;
        }
        let want = word.map(str::trim).filter(|w| !w.is_empty());
        if self.pick(kind).list.is_none() {
            self.pick_mut(kind).want = Some(QueuedPick {
                word: want.map(str::to_string),
                default: ARGUMENT_SETS_DEFAULT,
            });
            return;
        }
        if let Some(want) = want {
            let none =
                (kind == Kind::Persona).then_some(self.config.text.persona_box.none.as_str());
            if let Some(list) = self.pick(kind).list.as_deref()
                && let Some(id) = match_pick(list, want, none)
            {
                self.apply_pick(kind, id, ARGUMENT_SETS_DEFAULT);
                return;
            }
        }
        self.open_pick_box(kind);
    }

    /// `/new [预设]`：开新会话；带了预设名且认得出唯一一个能用的，这个新会话直接用它（不动全局默认），认不出就开预设框。
    pub(super) fn new_session_with(&mut self, word: Option<&str>) {
        let want = word.map(str::trim).filter(|w| !w.is_empty());
        let matched = want.and_then(|w| {
            self.talk
                .preset
                .list
                .as_deref()
                .and_then(|list| match_pick(list, w, None))
        });
        self.new_session_preset(matched.clone());
        if want.is_some() && matched.is_none() {
            if self.talk.preset.list.is_some() {
                self.open_pick_box(Kind::Preset);
            } else {
                self.talk.preset.want = Some(QueuedPick {
                    word: want.map(str::to_string),
                    default: false,
                });
            }
        }
    }

    /// 列表读回来后执行排队的请求：来自 `/persona`、`/preset` 的走 `pick_command`（写默认），来自 `/new 预设` 的只给新会话选用。
    pub(super) fn run_queued_pick(&mut self, kind: Kind, queued: QueuedPick) {
        if queued.default {
            self.pick_command(kind, queued.word.as_deref());
            return;
        }
        let matched = queued.word.as_deref().and_then(|w| {
            self.pick(kind)
                .list
                .as_deref()
                .and_then(|list| match_pick(list, w, None))
        });
        if let Some(id) = matched {
            self.apply_pick(kind, id, false);
        } else {
            self.open_pick_box(kind);
        }
    }
}

/// 照名字找唯一一个能用的人格或预设：先找编号或名字不分大小写完全对上的（人格里空编号也认「无人格」/`none`/`-`），
/// 没有再模糊搜；恰好对上一个交回编号，零个或多个交回 `None`。
pub(super) fn match_pick(list: &[Persona], word: &str, none_label: Option<&str>) -> Option<String> {
    let want = word.trim().to_lowercase();
    if want.is_empty() {
        return None;
    }
    let usable_list: Vec<&Persona> = usable(list).map(|i| &list[i]).collect();
    let is_none_word = |p: &Persona| {
        p.id.is_empty()
            && (want == "-"
                || want == "none"
                || none_label.is_some_and(|label| label.to_lowercase() == want))
    };
    let exact: Vec<&Persona> = usable_list
        .iter()
        .copied()
        .filter(|p| {
            p.id.to_lowercase() == want || p.label().to_lowercase() == want || is_none_word(p)
        })
        .collect();
    if exact.len() == 1 {
        return Some(exact[0].id.clone());
    }
    let ranked = crate::fuzzy::rank(&want, usable_list, |p| vec![p.id.as_str(), p.label()]);
    (ranked.len() == 1).then(|| ranked[0].id.clone())
}

#[cfg(test)]
mod tests {
    use super::match_pick;
    use crate::app::new_session::Kind;
    use crate::app::test_support::app;
    use crate::core::{Command, Persona};
    use crate::transcript::Link;

    fn item(id: &str, name: &str, problem: Option<&str>) -> Persona {
        Persona {
            id: id.into(),
            name: Some(name.into()),
            summary: None,
            problem: problem.map(str::to_string),
            avatar: None,
            seed: None,
            seeds: None,
            tokens: None,
        }
    }

    #[test]
    fn exact_and_fuzzy_match_skip_broken_items() {
        let list = vec![
            item("", "无人格", None),
            item("code", "写代码", None),
            item("broken", "坏掉的", Some("bad")),
            item("write", "写作", None),
        ];
        assert_eq!(match_pick(&list, "code", None).as_deref(), Some("code"));
        assert_eq!(match_pick(&list, "写代码", None).as_deref(), Some("code"));
        assert_eq!(match_pick(&list, "wri", None).as_deref(), Some("write"));
        assert_eq!(match_pick(&list, "broken", None), None);
        assert_eq!(
            match_pick(&list, "无人格", Some("无人格")).as_deref(),
            Some("")
        );
        assert_eq!(match_pick(&list, "-", Some("无人格")).as_deref(), Some(""));
    }

    #[test]
    fn new_with_preset_uses_it_without_changing_default() {
        let (mut app, mut sent) = app();
        app.talk.transcript.link = Link::Ready;
        app.picks_configured(None, Some("chat".into()));
        app.listed(
            Kind::Preset,
            vec![item("chat", "日常", None), item("code", "编程", None)],
        );
        let drain = |rx: &mut tokio::sync::mpsc::UnboundedReceiver<Command>| -> Vec<Command> {
            std::iter::from_fn(|| rx.try_recv().ok()).collect()
        };
        let _ = drain(&mut sent);
        app.new_session_with(Some("code"));
        assert_eq!(app.talk.preset.chosen.as_deref(), Some("code"));
        let cmds = drain(&mut sent);
        assert!(
            cmds.iter()
                .any(|c| matches!(c, Command::Preset(id) if id == "code")),
            "/new 预设 应选用该预设：{cmds:?}"
        );
        assert!(
            !cmds.iter().any(|c| matches!(c, Command::SetDefault { .. })),
            "/new 预设 不应改写全局默认：{cmds:?}"
        );
    }

    #[test]
    fn new_with_preset_queued_before_list_does_not_change_default() {
        let (mut app, mut sent) = app();
        app.talk.transcript.link = Link::Ready;
        app.picks_configured(None, Some("chat".into()));
        assert!(app.talk.preset.list.is_none());
        let drain = |rx: &mut tokio::sync::mpsc::UnboundedReceiver<Command>| -> Vec<Command> {
            std::iter::from_fn(|| rx.try_recv().ok()).collect()
        };
        let _ = drain(&mut sent);
        app.new_session_with(Some("code"));
        app.listed(
            Kind::Preset,
            vec![item("chat", "日常", None), item("code", "编程", None)],
        );
        assert_eq!(app.talk.preset.chosen.as_deref(), Some("code"));
        let cmds = drain(&mut sent);
        assert!(
            !cmds.iter().any(|c| matches!(c, Command::SetDefault { .. })),
            "列表未到时排队的 /new 预设不应改写全局默认：{cmds:?}"
        );
    }
}
