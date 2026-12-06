//! shell 里按 `Ctrl+V` 的脚本那一半（2026-12-06 主人：fish 里剪贴板有图却没收成时，脚本退回 `fish_clipboard_paste`，图的字节
//! 被当字插进命令行，回车后一行行当命令跑）：程序交回块上的字的插进命令行；交回退出码 3 的（剪贴板里有图、贴不上）印出它给的
//! 原因，不退回 shell 自己的粘贴。fish 自己的粘贴会去读的 `wl-paste` 换成一个交出「图的字节」的假程序，看它有没有被插进来。
#![cfg(unix)]

mod support;

use std::path::PathBuf;

use support::shell::{Hooked, SHELLS, installed};

/// `Ctrl+V`。
const CTRL_V: &[u8] = b"\x16";

/// fish 自己的粘贴读到的东西（真机上是图的字节）。
const LEAKED: &str = "LEAKEDPNGBYTES";

/// 放假 `wl-paste` 的目录（交出 [`LEAKED`]），一种 shell 一个。
fn board(shell: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("miyu-ctrl-v-{shell}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("建得了");
    let program = dir.join("wl-paste");
    std::fs::write(&program, format!("#!/bin/sh\nprintf '{LEAKED}'\n")).expect("写得进");
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).expect("可执行");
    dir
}

/// 启动文件里接上假的剪贴板（fish 自己的粘贴有 Wayland、有 `wl-paste` 就读它）。
fn startup(shell: &str, dir: &std::path::Path) -> String {
    let dir = dir.display();
    match shell {
        "fish" => format!("set -gx WAYLAND_DISPLAY wayland-test\nset -gx PATH '{dir}' $PATH"),
        _ => format!("export WAYLAND_DISPLAY=wayland-test\nexport PATH='{dir}':$PATH"),
    }
}

#[test]
fn a_picture_that_cannot_be_pasted_says_why_and_never_falls_back_to_the_shell_paste() {
    for shell in SHELLS.into_iter().filter(|s| installed(s)) {
        let dir = board(shell);
        let hint = "剪贴板里的图片读取失败，未粘贴";
        let mut sh = Hooked::start_with(
            shell,
            &startup(shell, &dir),
            &[("paste", hint), ("paste_code", "3")],
        );
        sh.tui.key(CTRL_V);
        sh.wait_calls("调了 paste", |calls| {
            calls.iter().any(|c| c.starts_with("paste"))
        });
        sh.tui.wait_until(&format!("{shell} 印出原因"), |lines| {
            lines.iter().any(|l| l.contains(hint))
        });
        sh.tui.pump(std::time::Duration::from_millis(500));
        let screen = sh.tui.lines().join("\n");
        assert!(
            !screen.contains(LEAKED),
            "{shell} 退回了自己的粘贴：\n{screen}"
        );
        assert!(
            sh.tui.lines().iter().any(|l| l.trim_end() == "P$"),
            "{shell} 命令行还在、是空的：\n{screen}"
        );
        drop(std::fs::remove_dir_all(&dir));
    }
}

#[test]
fn a_pasted_picture_block_lands_on_the_command_line() {
    for shell in SHELLS.into_iter().filter(|s| installed(s)) {
        let dir = board(shell);
        let mut sh = Hooked::start_with(
            shell,
            &startup(shell, &dir),
            &[("paste", "[图片 1]"), ("paste_code", "0")],
        );
        sh.tui.key(CTRL_V);
        sh.wait_command_line("[图片 1]");
        drop(std::fs::remove_dir_all(&dir));
    }
}
