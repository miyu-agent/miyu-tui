//! 撤销放回输入框的那句带的附件（蓝图 `tui.md`「输入框」第 7 条）：输入历史里找不到这句（网页发的、一次撤几句、历史清掉了）
//! 也照撤掉的那几句正文带的附件放回来，再发引用核心存好的那一份（2026-12-17，LiteMiyu 第 6 节第 5 条同类，core1 转主人：bug 直接修）。

use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
use tokio::sync::mpsc::UnboundedReceiver;

use crate::app::App;
use crate::app::test_support::app;
use crate::core::{Attached, Command, Kept, Outgoing, Push, Report, Span, Update};
use crate::transcript::Link;

/// 连着会话 `s1`、闲着的界面。
fn ready() -> (App, UnboundedReceiver<Command>) {
    let (mut app, sent) = app();
    app.talk.transcript.link = Link::Ready;
    app.talk.transcript.session = Some("s1".into());
    (app, sent)
}

/// 撤销成了：核心先推 `turn.reverted`，再回撤销的回应（`said` 是撤掉的全文）。
fn undone(app: &mut App, span: Span, said: &str) {
    app.core(Update::Push(Push::Reverted(span)));
    app.core(Update::Undone {
        restore: false,
        report: Report {
            turns: 1,
            said: Some(said.into()),
            ..Report::default()
        },
    });
}

/// 按回车，交回发出去的那一句的附件。
fn enter(app: &mut App, sent: &mut UnboundedReceiver<Command>) -> Vec<Outgoing> {
    while sent.try_recv().is_ok() {}
    app.handle(Event::Key(KeyEvent::new(
        KeyCode::Enter,
        KeyModifiers::NONE,
    )));
    let got: Vec<Command> = std::iter::from_fn(|| sent.try_recv().ok()).collect();
    got.into_iter()
        .find_map(|c| match c {
            Command::Send { files, .. } => Some(files),
            _ => None,
        })
        .expect("发出去了一句")
}

fn kept(blob: &str) -> Outgoing {
    Outgoing::Kept(Kept {
        blob: Some(blob.into()),
        name: Some("晚霞.png".into()),
        media_type: Some("image/png".into()),
        path: None,
    })
}

/// 晚霞.png：核心存好的那一份是 `sha256:aa`；`path` 没有的是剪贴板贴的。
fn sunset(path: Option<&str>) -> Attached {
    Attached {
        media_type: "image/png".into(),
        name: Some("晚霞.png".into()),
        path: path.map(str::to_string),
        path_only: false,
        blob: Some("sha256:aa".into()),
    }
}

#[test]
fn an_undone_line_sent_elsewhere_comes_back_with_its_image() {
    let (mut app, mut sent) = ready();
    // 网页发的一句（补发来的，这个界面的输入历史里没有）：字后面接一张图，字里没写块上的字
    app.core(Update::Push(Push::Said {
        seq: 5,
        text: "看看这张".into(),
        attached: vec![sunset(None)],
    }));
    app.talk.transcript.entries.last_mut().unwrap().turn = Some(6);
    let whole_turn = Span {
        turns: vec![6],
        from: None,
        messages: Vec::new(),
    };
    undone(&mut app, whole_turn, "看看这张");
    let draft = app.typing.input.editor.draft();
    assert_eq!(draft.text, "看看这张 [图片 1]", "图的块接在字后面");
    assert_eq!(
        draft.attachments(),
        [kept("sha256:aa")],
        "图跟着回来，引用核心存着的那一份"
    );
    assert_eq!(
        enter(&mut app, &mut sent),
        [kept("sha256:aa")],
        "再发直接引用，不重传"
    );
}

#[test]
fn two_lines_undone_together_keep_their_paste_block_and_image() {
    let (mut app, mut sent) = ready();
    // 在这个界面发的一句：字、一大段粘贴（收成块）、一张图（本机的文件）
    let long: String = (1..=30).map(|n| format!("第 {n} 行\n")).collect();
    app.paste("看这段");
    app.paste(&long);
    app.typing.input.attach("/tmp/晚霞.png".into(), "image");
    let typed = app.typing.input.editor.draft();
    assert_eq!(typed.blocks.len(), 2, "粘贴块和图各一块：{typed:?}");
    let full = typed.expand();
    assert_eq!(
        enter(&mut app, &mut sent),
        [std::path::PathBuf::from("/tmp/晚霞.png")]
    );
    app.core(Update::Push(Push::UserMessage(5)));
    // 核心推来这一句带的：配上存好的那一份
    app.core(Update::Push(Push::SentAttached {
        seq: 5,
        attached: vec![Attached {
            blob: Some("sha256:bb".into()),
            ..sunset(Some("/tmp/晚霞.png"))
        }],
    }));
    // 排着又说了一句，两句一起撤（核心回的全文一句一行，输入历史里没有这样的一条）
    app.paste("再说一句");
    enter(&mut app, &mut sent);
    app.core(Update::Push(Push::UserMessage(6)));
    let two = Span {
        turns: vec![7],
        from: Some(6),
        messages: vec![5, 6],
    };
    undone(&mut app, two, &format!("{full}\n再说一句"));
    let draft = app.typing.input.editor.draft();
    assert_eq!(draft.expand(), format!("{full}\n再说一句"), "全文不变");
    let pasted = draft.blocks.iter().find(|b| b.attachment.is_none());
    assert_eq!(
        pasted.map(|b| &*b.text),
        Some(long.as_str()),
        "粘贴的还是一块：{draft:?}"
    );
    let image = Outgoing::Kept(Kept {
        blob: Some("sha256:bb".into()),
        name: Some("晚霞.png".into()),
        media_type: Some("image/png".into()),
        path: Some("/tmp/晚霞.png".into()),
    });
    assert_eq!(
        draft.attachments(),
        std::slice::from_ref(&image),
        "图跟着回来，引用核心存着的那一份"
    );
    assert_eq!(enter(&mut app, &mut sent), [image]);
}
