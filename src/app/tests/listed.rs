//! 列进来的场所会话（核心 VL-1，蓝图「会话列表」第 1 条子条）：组名照软件包列表记，只读的（不带 `operable`）改名、删除、
//! 置顶当场说「这个会话只能看」、不发，能操作的照本机会话办；做完、在问都不弹通知、不画圆点。

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::core::{Command, EndReason, PackageEntry, Push, SessionChange, SessionInfo, Update};
use crate::input::Draft;
use crate::notify::Notifier;

/// 语音助手列进来的那个会话。
const VOICE: &str = "voice:private:owner";

fn drained(sent: &mut tokio::sync::mpsc::UnboundedReceiver<Command>) -> Vec<Command> {
    std::iter::from_fn(|| sent.try_recv().ok()).collect()
}

fn listed(busy: bool) -> SessionInfo {
    SessionInfo {
        session: VOICE.into(),
        listed_by: Some("voice-assistant".into()),
        busy,
        ..SessionInfo::default()
    }
}

fn notice(app: &crate::app::App) -> Option<&str> {
    app.typing.notice.as_ref().map(|n| n.text.as_str())
}

/// 照 kitty 认的通知（不看跑测试这台机器的终端）：弹了的都在 `outbox` 里。
fn kitty(app: &mut crate::app::App) {
    let config = app.config.clone();
    app.notifier = Notifier::new(
        config.notify.clone(),
        config.text.notify.clone(),
        |name| (name == "TERM").then(|| "xterm-kitty".to_string()),
        None,
    );
}

#[test]
fn group_names_follow_the_package_list_into_the_open_session_list() {
    let (mut app, _sent) = crate::app::test_support::app();
    app.boxes.session_list = Some(crate::session_list::SessionList::default());
    let voice = PackageEntry {
        id: "voice-assistant".into(),
        state: None,
        icon: None,
        name: Some("语音助手".into()),
        group: None,
        sessions: Some("语音".into()),
    };
    app.packages_arrived(&[voice]);
    assert_eq!(
        app.talk
            .listed_groups
            .get("voice-assistant")
            .map(String::as_str),
        Some("语音")
    );
    let open = app.boxes.session_list.as_ref().map(|l| &l.groups);
    assert_eq!(open, Some(&app.talk.listed_groups), "开着的列表跟着换");
}

#[test]
fn renaming_deleting_and_pinning_a_listed_session_are_refused_here() {
    let (mut app, mut sent) = crate::app::test_support::app();
    app.talk.transcript.session = Some(VOICE.into());
    app.talk.sessions_seen = Some(vec![listed(false)]);
    assert!(app.talk.view_only(), "输入框照它写只能看");
    drained(&mut sent);
    app.submit(Draft::plain("/rename 新名字"));
    assert!(drained(&mut sent).is_empty(), "改名不发");
    assert_eq!(notice(&app), Some("这个会话只能看"));
    app.typing.notice = None;
    app.submit(Draft::plain("/delete"));
    assert!(drained(&mut sent).is_empty(), "删除不发");
    assert_eq!(
        app.talk.transcript.session.as_deref(),
        Some(VOICE),
        "不回首页"
    );
    // 会话列表里选中它按 Ctrl+P、Ctrl+D（两次）：都不发。
    let mut list = crate::session_list::SessionList::default();
    list.replace(vec![listed(false)]);
    app.boxes.session_list = Some(list);
    let ctrl = |c| KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL);
    app.typing.notice = None;
    app.sessions_key(ctrl('p'));
    assert_eq!(notice(&app), Some("这个会话只能看"));
    app.sessions_key(ctrl('d'));
    app.sessions_key(ctrl('d'));
    assert!(drained(&mut sent).is_empty(), "置顶、删除不发");
}

/// 还是要说的：核心回 `venue_session`，照拒绝的规矩弹只能看（同日志坏了的那一句），不当认不得的原话写进正文。
#[test]
fn speaking_into_a_listed_session_says_it_is_view_only() {
    let (mut app, _sent) = crate::app::test_support::app();
    app.core(Update::Refused {
        reason: Some("venue_session".into()),
        message: "venue sessions are read-only".into(),
    });
    let want = "这个会话只能看，不能接着聊：输入 /new 新开会话";
    assert_eq!(notice(&app), Some(want));
}

#[test]
fn a_listed_session_that_finishes_is_neither_marked_nor_told() {
    let (mut app, _sent) = crate::app::test_support::app();
    kitty(&mut app);
    app.talk.transcript.session = Some("mine".into());
    let mine_busy = SessionInfo {
        session: "other".into(),
        busy: true,
        ..SessionInfo::default()
    };
    app.talk.sessions_seen = Some(vec![listed(true), mine_busy.clone()]);
    app.note_finished(&SessionChange::Entry(Box::new(listed(false))));
    assert!(app.talk.unseen.is_empty(), "不画圆点");
    assert!(app.notifier.outbox().is_empty(), "不弹「回答完了」");
    // 对照：本机的后台会话照弹。
    let done = SessionInfo {
        busy: false,
        ..mine_busy
    };
    app.note_finished(&SessionChange::Entry(Box::new(done)));
    assert!(!app.notifier.outbox().is_empty());
}

#[test]
fn watching_a_listed_session_does_not_pop_a_notice_when_a_turn_ends() {
    let (mut app, _sent) = crate::app::test_support::app();
    kitty(&mut app);
    let turn = |app: &mut crate::app::App| {
        // 带 `trigger` 的才是人开的一轮（没有的是手动压缩，本来就不弹）。
        app.core(Update::Push(Push::TurnStarted(1, Some(1))));
        app.core(Update::Push(Push::TurnEnded(EndReason::Completed)));
        app.notifier.outbox()
    };
    // 对照：看着本机会话，一轮答完照弹。
    app.talk.transcript.session = Some("mine".into());
    assert!(!turn(&mut app).is_empty());
    app.talk.transcript.session = Some(VOICE.into());
    app.talk.sessions_seen = Some(vec![listed(false)]);
    assert!(turn(&mut app).is_empty(), "看着列进来的场所会话：不弹");
    app.talk.sessions_seen = Some(vec![operable()]);
    assert!(turn(&mut app).is_empty(), "能操作的那个也不弹（主人定）");
}

/// 能操作的那个（核心 VL-1 补的 `operable`，语音助手的会话）。
fn operable() -> SessionInfo {
    SessionInfo {
        operable: true,
        ..listed(false)
    }
}

/// 核心 VL-1 补：能操作的那个照本机会话办，输入框不写只读，改名、置顶、删除照常发给核心。
#[test]
fn an_operable_listed_session_is_renamed_pinned_and_deleted_like_a_local_one() {
    let (mut app, mut sent) = crate::app::test_support::app();
    app.talk.transcript.session = Some(VOICE.into());
    app.talk.sessions_seen = Some(vec![operable()]);
    assert!(!app.talk.view_only(), "输入框照常");
    drained(&mut sent);
    app.submit(Draft::plain("/rename 新名字"));
    let got = drained(&mut sent);
    assert!(
        matches!(got.as_slice(), [Command::Rename(Some(_))]),
        "{got:?}"
    );
    let mut list = crate::session_list::SessionList::default();
    list.replace(vec![operable()]);
    app.boxes.session_list = Some(list);
    app.sessions_key(KeyEvent::new(KeyCode::Char('p'), KeyModifiers::CONTROL));
    let got = drained(&mut sent);
    assert!(matches!(got.as_slice(), [Command::Pin { .. }]), "{got:?}");
    app.boxes.session_list = None;
    app.submit(Draft::plain("/delete"));
    let got = drained(&mut sent);
    let deleted = got
        .iter()
        .any(|c| matches!(c, Command::Delete(s) if s == VOICE));
    assert!(deleted, "{got:?}");
}

/// 在语音会话里打 `!` 跑命令：核心回 `shell_not_allowed`，原话「只有你本人可以在这里运行命令」对主人不对，照「这个会话不能
/// 跑命令」说（同没有 shell 的会话）。
#[test]
fn a_bang_command_refused_here_says_this_session_cannot_run_commands() {
    let (mut app, _sent) = crate::app::test_support::app();
    app.core(Update::Unsent {
        reason: Some("shell_not_allowed".into()),
        message: "只有你本人可以在这里运行命令。".into(),
    });
    assert_eq!(notice(&app), Some("这个会话不能跑命令"));
}

#[test]
fn only_a_platform_archive_is_an_archive_a_local_one_goes_on_like_a_normal_session() {
    // 2026-12-22 主人：迁移过来的会话直接能接着聊。本机的存档人一发话核心就转成普通会话（核心 ARC-2），输入框不写「这是存档」；
    // 通讯平台的存档核心转不了、照旧回 `archived`，照旧写。
    let (mut app, _sent) = crate::app::test_support::app();
    let local = "019a0000-0000-7000-8000-000000000001";
    app.talk.sessions_seen = Some(vec![
        SessionInfo {
            session: local.into(),
            archived: true,
            ..SessionInfo::default()
        },
        SessionInfo {
            archived: true,
            operable: true,
            ..listed(false)
        },
    ]);
    app.talk.transcript.session = Some(local.into());
    assert!(!app.talk.archived(), "本机的存档照普通会话");
    app.talk.transcript.session = Some(VOICE.into());
    assert!(app.talk.archived(), "通讯平台的存档转不了");
}
