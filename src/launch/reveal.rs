//! 在文件管理器里选中一个文件（蓝图 `tui.md`「文件修改」第 2a 条，2026-12-23 主人）：Linux 经 D-Bus 问
//! `org.freedesktop.FileManager1`，没有的退回打开所在的文件夹；macOS `open -R`；Windows `explorer /select`。要等程序答话，在
//! 后台线程里叫（`opener.rs`）。

use std::path::Path;

use super::Env;

/// 在文件管理器里选中 `path`（绝对路径，文件在）；没有能用的程序是 `false`。
#[cfg(all(unix, not(target_os = "macos")))]
pub(super) fn reveal(path: &Path, env: &Env) -> bool {
    show_items(path, env)
        || path.parent().is_some_and(|dir| {
            let mut open = env.command("xdg-open");
            open.arg(dir);
            super::spawn(open)
        })
}

#[cfg(target_os = "macos")]
pub(super) fn reveal(path: &Path, env: &Env) -> bool {
    let mut open = env.command("open");
    open.arg("-R").arg(path);
    super::finished(open) == Some(true)
}

#[cfg(windows)]
pub(super) fn reveal(path: &Path, env: &Env) -> bool {
    use std::os::windows::process::CommandExt;
    // `explorer` 成了退出码也是 1：起得来就算。
    let mut explorer = env.command("explorer.exe");
    explorer.raw_arg(select_arg(&path.display().to_string()));
    super::spawn(explorer)
}

/// 交给 `explorer` 的那一截命令行：它自己拆命令行，引号只能包着路径，整个参数包起来（Rust 遇到空格的做法）它就不认，打开的是
/// 「文档」。Windows 的路径里没有引号，不用转义；它只认 `\`。
#[cfg_attr(not(windows), allow(dead_code))]
pub(super) fn select_arg(path: &str) -> String {
    format!("/select,\"{}\"", path.replace('/', "\\"))
}

/// `ShowItems`：叫得动 D-Bus 的三个程序，装着哪个用哪个；叫了没成（没有文件管理器认这个接口、没有会话总线）是 `false`，换一个
/// 程序去叫也一样，不再试。
#[cfg(all(unix, not(target_os = "macos")))]
fn show_items(path: &Path, env: &Env) -> bool {
    const NAME: &str = "org.freedesktop.FileManager1";
    const OBJECT: &str = "/org/freedesktop/FileManager1";
    let uri = uri(path);
    let calls: [(&str, Vec<String>); 3] = [
        (
            "gdbus",
            vec![
                "call".into(),
                "--session".into(),
                format!("--dest={NAME}"),
                format!("--object-path={OBJECT}"),
                format!("--method={NAME}.ShowItems"),
                format!("['{uri}']"),
                "''".into(),
            ],
        ),
        (
            "busctl",
            [
                "--user",
                "call",
                NAME,
                OBJECT,
                NAME,
                "ShowItems",
                "ass",
                "1",
            ]
            .into_iter()
            .chain([uri.as_str(), ""])
            .map(Into::into)
            .collect(),
        ),
        (
            "dbus-send",
            vec![
                "--session".into(),
                "--print-reply".into(),
                format!("--dest={NAME}"),
                OBJECT.into(),
                format!("{NAME}.ShowItems"),
                format!("array:string:{uri}"),
                "string:".into(),
            ],
        ),
    ];
    calls
        .into_iter()
        .find_map(|(program, args)| {
            let mut command = env.command(program);
            command.args(args);
            super::finished(command)
        })
        .unwrap_or(false)
}

/// 文件的地址（RFC 3986）：不保留的字符和 `/` 照原样，别的一个字节一个 `%XX`。中文、空格、`#`、`%` 不转义，文件管理器认成别的
/// 文件；`'`、`,` 不转义，会在 `gdbus` 的字串、`dbus-send` 的数组里断开。
#[cfg(all(unix, not(target_os = "macos")))]
pub(super) fn uri(path: &Path) -> String {
    use std::fmt::Write;
    use std::os::unix::ffi::OsStrExt;
    path.as_os_str()
        .as_bytes()
        .iter()
        .fold(String::from("file://"), |mut out, &b| {
            if b.is_ascii_alphanumeric() || b"-._~/".contains(&b) {
                out.push(char::from(b));
            } else {
                write!(out, "%{b:02X}").unwrap_or_default();
            }
            out
        })
}
