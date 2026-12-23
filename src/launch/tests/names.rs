//! 哪些打开就会运行、交给 `explorer` 的命令行：三个系统的名单在哪个系统上都查。

use crate::launch::reveal::select_arg;
use crate::launch::runs::{LINUX, MAC, WINDOWS, listed, windows_name};

#[test]
fn what_would_run_is_known_by_its_name() {
    for name in [
        "a.exe", "a.BAT", "a.cmd", "a.ps1", "a.js", "a.vbs", "a.lnk", "a.msi", "a.py",
    ] {
        assert!(listed(windows_name(name), WINDOWS), "{name}");
    }
    for name in ["a.exe.", "a.exe. ", "a.exe::$DATA", "a.exe:b.txt"] {
        assert!(
            listed(windows_name(name), WINDOWS),
            "系统当 a.exe 开：{name}"
        );
    }
    assert!(listed("a.command", MAC) && listed("a.app", MAC));
    assert!(listed("a.desktop", LINUX) && listed("a.AppImage", LINUX));
    for name in ["说明.md", "exe", "a.exe.txt", "Makefile", "a.rs"] {
        assert!(!listed(windows_name(name), WINDOWS), "{name}");
        assert!(!listed(name, MAC) && !listed(name, LINUX), "{name}");
    }
    assert!(listed("a.xyz", ".COM .XYZ"), "`PATHEXT` 带点的写法也认");
}

#[test]
fn explorer_gets_the_path_alone_in_quotes() {
    // 引号只包路径：整个参数包起来的话 `explorer` 打开的是「文档」；路径里的空格、逗号都在引号里。
    assert_eq!(
        select_arg(r"C:\我的 项目\a, b.txt"),
        r#"/select,"C:\我的 项目\a, b.txt""#
    );
    assert_eq!(
        select_arg("C:/w/a.rs"),
        r#"/select,"C:\w\a.rs""#,
        "只认 `\\`"
    );
}
