//! 复制：先写系统剪贴板，用不了的才发 OSC 52。

use std::cell::RefCell;

use super::{Os, Place, Run, Writer, copy_with, writers};

fn names(list: &[Writer]) -> Vec<&'static str> {
    list.iter()
        .map(|w| match w {
            Writer::Native => "native",
            Writer::Command(cmd, _) => cmd,
        })
        .collect()
}

#[test]
fn each_platform_writes_its_system_clipboard_first() {
    // 2026-12-02 主人在 Mac 上报：选中的字没进剪贴板（原来只发 OSC 52，「终端」不认）。
    let native = Place {
        native: true,
        ..Place::default()
    };
    assert_eq!(names(&writers(Os::Mac, native)), ["native", "pbcopy"]);
    assert_eq!(
        names(&writers(Os::Mac, Place::default())),
        ["pbcopy"],
        "进程里写不了（测具起的界面）：pbcopy"
    );
    assert_eq!(names(&writers(Os::Windows, native)), ["native"]);
    let desktop = Place {
        wayland: true,
        x11: true,
        ..Place::default()
    };
    assert_eq!(
        names(&writers(Os::Linux, desktop)),
        ["wl-copy", "xclip", "xsel"]
    );
    let x11 = Place {
        x11: true,
        ..Place::default()
    };
    assert_eq!(names(&writers(Os::Linux, x11)), ["xclip", "xsel"]);
    assert!(
        writers(Os::Linux, Place::default()).is_empty(),
        "没有图形界面：只有 OSC 52"
    );
    let ssh = Place {
        ssh: true,
        native: true,
        wayland: true,
        x11: true,
    };
    for os in [Os::Mac, Os::Windows, Os::Linux] {
        assert!(
            writers(os, ssh).is_empty(),
            "经 SSH 连过来：那台机器的剪贴板不是人手边的，只发 OSC 52"
        );
    }
}

/// 假的系统剪贴板：`works` 里的办法写得成，记下写了什么。
struct Fake {
    works: Vec<Writer>,
    wrote: RefCell<Vec<(Writer, String)>>,
}

impl Run for Fake {
    fn write(&self, writer: Writer, text: &str) -> bool {
        self.wrote.borrow_mut().push((writer, text.to_string()));
        self.works.contains(&writer)
    }
}

#[test]
fn osc52_is_only_sent_when_no_system_clipboard_took_it() {
    let list = [
        Writer::Command("wl-copy", &[]),
        Writer::Command("xclip", &[]),
    ];
    let fake = Fake {
        works: vec![list[1]],
        wrote: RefCell::new(Vec::new()),
    };
    let mut out = Vec::new();
    copy_with("中文", &list, &fake, &mut out).unwrap();
    assert!(out.is_empty(), "系统剪贴板写成了：不发 OSC 52");
    assert_eq!(fake.wrote.borrow().len(), 2, "第一个没成，接着试第二个");
    let none = Fake {
        works: Vec::new(),
        wrote: RefCell::new(Vec::new()),
    };
    copy_with("中文", &list, &none, &mut out).unwrap();
    assert_eq!(out, b"\x1b]52;c;5Lit5paH\x07", "都没成：发 OSC 52");
    let mut bare = Vec::new();
    copy_with("f", &[], &none, &mut bare).unwrap();
    assert_eq!(bare, b"\x1b]52;c;Zg==\x07");
}

#[cfg(unix)]
#[test]
fn a_command_gets_the_text_on_its_input_and_a_stuck_one_is_cut_off() {
    let dir = std::env::temp_dir().join(format!("miyu-copy-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("got");
    let script = format!("cat > '{}'", file.display());
    assert!(super::feed("sh", &["-c", &script], "选中的字\n第二行"));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "选中的字\n第二行");
    assert!(!super::feed("false", &[], "x"), "失败退出的不算写成");
    assert!(!super::feed("no-such-clipboard-tool", &[], "x"));
    let t = std::time::Instant::now();
    assert!(!super::feed("sleep", &["5"], "x"), "卡住的到点放弃");
    assert!(t.elapsed() < std::time::Duration::from_secs(3));
    std::fs::remove_dir_all(&dir).unwrap_or_default();
}
