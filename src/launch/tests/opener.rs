//! 打开、在文件夹里选中（蓝图 `tui.md`「文件修改」第 2a 条）：假的 `gdbus`、`busctl`、`dbus-send`、`xdg-open`、`gio` 收到什么。

use std::path::{Path, PathBuf};

use super::linux::Fake;
use crate::launch::opener::{Outcome, What, act};
use crate::launch::reveal::uri;

/// 装着 `programs` 这几个假程序，文件夹里放一个 `name`（写着 `body`）：交回假的一套和那个文件。
fn with_file(tag: &str, programs: &[&str], name: &str, body: &[u8]) -> (Fake, PathBuf) {
    let fake = Fake::new(
        tag,
        programs,
        "text/markdown",
        "typora.desktop",
        &[("typora.desktop", false)],
    );
    let file = fake.dir().join(name);
    std::fs::write(&file, body).unwrap();
    (fake, file)
}

#[test]
fn the_address_escapes_everything_that_is_not_plain() {
    let made = uri(Path::new("/w/说 明/#1 100%'a,b'?.md"));
    assert_eq!(
        made,
        "file:///w/%E8%AF%B4%20%E6%98%8E/%231%20100%25%27a%2Cb%27%3F.md"
    );
    assert_eq!(
        uri(Path::new("/w/a-b_c.~1/x.rs")),
        "file:///w/a-b_c.~1/x.rs"
    );
}

#[test]
fn the_file_manager_is_asked_to_select_the_file() {
    let name = "说明 #1 100%.md";
    let escaped = "%E8%AF%B4%E6%98%8E%20%231%20100%25.md";
    let to = "org.freedesktop.FileManager1";
    let at = "/org/freedesktop/FileManager1";
    for (tag, programs) in [
        ("gdbus", &["gdbus", "busctl", "dbus-send", "xdg-open"][..]),
        ("busctl", &["busctl", "dbus-send", "xdg-open"][..]),
        ("dbus-send", &["dbus-send", "xdg-open"][..]),
    ] {
        let (fake, file) = with_file(tag, programs, name, b"x");
        let uri = format!("file://{}/{escaped}", fake.dir().display());
        assert_eq!(act(What::Reveal, &file, &fake.env(None)), Outcome::Done);
        let want = match tag {
            "gdbus" => format!(
                "gdbus call --session --dest={to} --object-path={at} --method={to}.ShowItems ['{uri}'] ''"
            ),
            // 最后一个参数是空的：`echo` 留一个空格，`logged` 去掉了。
            "busctl" => format!("busctl --user call {to} {at} {to} ShowItems ass 1 {uri}"),
            _ => format!(
                "dbus-send --session --print-reply --dest={to} {at} {to}.ShowItems array:string:{uri} string:"
            ),
        };
        assert_eq!(fake.logged(), want);
    }
}

#[test]
fn without_a_file_manager_to_ask_the_folder_is_opened() {
    let (fake, file) = with_file("folder", &["xdg-open"], "a.md", b"x");
    fake.refuses("gdbus");
    assert_eq!(act(What::Reveal, &file, &fake.env(None)), Outcome::Done);
    assert_eq!(fake.logged(), format!("xdg-open {}", fake.dir().display()));
    let (none, file) = with_file("no-folder", &[], "a.md", b"x");
    assert_eq!(act(What::Reveal, &file, &none.env(None)), Outcome::Nothing);
}

#[test]
fn a_file_that_would_run_is_selected_and_not_opened() {
    for (tag, name, body) in [
        ("elf", "tool", &b"\x7fELF\x02\x01"[..]),
        ("desktop", "a.desktop", b"[Desktop Entry]\n"),
        ("appimage", "a.AppImage", b"x"),
    ] {
        let (fake, file) = with_file(tag, &["xdg-mime", "gio", "gdbus"], name, body);
        assert_eq!(
            act(What::Open, &file, &fake.env(None)),
            Outcome::Selected,
            "{name}"
        );
        let got = fake.logged();
        assert!(got.starts_with("gdbus call "), "{name}：{got}");
        // 链接照它指向的文件看。
        let link = fake.dir().join("说明.md");
        std::os::unix::fs::symlink(&file, &link).unwrap();
        assert_eq!(
            act(What::Open, &link, &fake.env(None)),
            Outcome::Selected,
            "指向 {name} 的链接"
        );
    }
}

#[test]
fn a_plain_file_opens_and_a_gone_one_does_not() {
    let (fake, file) = with_file(
        "plain",
        &["xdg-mime", "gio", "gdbus"],
        "a.sh",
        b"#!/bin/sh\n",
    );
    assert_eq!(act(What::Open, &file, &fake.env(None)), Outcome::Done);
    let desktop = fake.dir().join("share/applications/typora.desktop");
    assert_eq!(
        fake.logged(),
        format!("gio launch {} {}", desktop.display(), file.display())
    );
    std::fs::write(fake.log(), "").unwrap();
    std::fs::remove_file(&file).unwrap();
    for what in [What::Open, What::Reveal] {
        assert_eq!(act(what, &file, &fake.env(None)), Outcome::Missing);
    }
    let socket = fake.dir().join("s");
    let _listening = std::os::unix::net::UnixListener::bind(&socket).unwrap();
    assert_eq!(
        act(What::Open, &socket, &fake.env(None)),
        Outcome::Missing,
        "套接字不开"
    );
    assert_eq!(std::fs::read_to_string(fake.log()).unwrap(), "");
}
