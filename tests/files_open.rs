//! 「文件修改」那一页打开文件、在文件夹里选中它（蓝图 `tui.md`「文件修改」第 2a 条，OF-6）：伪终端真 TUI、真核心，打开它的程序
//! 全是假的（界面的 `PATH` 只给它们），不开真的程序、文件管理器。
#![cfg(all(unix, not(target_os = "macos")))]

mod support;

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use miyu_session::testkit::{Play, Script};
use support::{Home, Tui, WAIT};

/// 只放了假程序的目录和它们记参数的日志：`xdg-mime` 说默认程序是 `viewer.desktop`；别的把名字和参数记下，再往标准输出、标准
/// 错误各写一句（真的 `gdbus` 成了就往标准输出写 `()`）。
fn fakes(home: &Home) -> (PathBuf, PathBuf) {
    let dir = home.root().join("fake-bin");
    let apps = home.root().join("fake-share/applications");
    std::fs::create_dir_all(&dir).expect("假程序目录");
    std::fs::create_dir_all(&apps).expect("桌面文件目录");
    let log = home.root().join("opened.log");
    std::fs::write(&log, "").expect("日志");
    for name in ["xdg-mime", "gio", "gdbus", "xdg-open"] {
        let body = if name == "xdg-mime" {
            "#!/bin/sh\nprintf '%s' 'viewer.desktop'\n".to_string()
        } else {
            format!(
                "#!/bin/sh\necho '{name}' \"$@\" >> '{}'\necho JUNK-OUT\necho JUNK-ERR >&2\n",
                log.display()
            )
        };
        let file = dir.join(name);
        std::fs::write(&file, body).expect("假程序");
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).expect("可执行");
    }
    std::fs::write(
        apps.join("viewer.desktop"),
        "[Desktop Entry]\nName=Viewer\nExec=viewer %U\n",
    )
    .expect("桌面文件");
    (dir, log)
}

/// 等日志里多出一行，交回那一行、清掉日志。
fn logged(tui: &mut Tui, log: &Path) -> String {
    let end = std::time::Instant::now() + WAIT;
    loop {
        let text = std::fs::read_to_string(log).unwrap_or_default();
        if text.ends_with('\n') {
            std::fs::write(log, "").expect("清日志");
            return text.trim_end().to_string();
        }
        assert!(
            std::time::Instant::now() < end,
            "等不到打开它的程序，屏幕是：\n{}",
            tui.lines().join("\n")
        );
        tui.pump(Duration::from_millis(50));
    }
}

#[test]
fn a_changed_file_opens_from_its_page_and_is_selected_in_its_folder() {
    const NAME: &str = "说明 #1 100%.md";
    let home = Home::with_tools(
        Script::new([
            Play::Calls(vec![(
                "write".into(),
                serde_json::json!({"file_path": NAME, "content": "# 说明\n"}).to_string(),
            )]),
            Play::Calls(vec![(
                "write".into(),
                serde_json::json!({"file_path": "工具.desktop", "content": "[Desktop Entry]\n"})
                    .to_string(),
            )]),
            Play::Says("写好了。"),
        ]),
        "",
    );
    let (bin, log) = fakes(&home);
    let share = home.root().join("fake-share").display().to_string();
    let mut tui = home.tui_with(
        "zh_CN.UTF-8",
        &[
            ("PATH", &bin.display().to_string()),
            ("BROWSER", ""),
            ("XDG_DATA_HOME", &share),
            ("XDG_DATA_DIRS", &share),
        ],
    );
    tui.wait_for("开放权限");
    tui.say("写一份说明");
    tui.wait_for("写好了。");
    tui.say("/files");
    let lines = tui.wait_for_all(&["切换文件", "所在文件夹", "Esc 返回"]);
    let file = home.work.join(NAME).display().to_string();

    // `d`：文件管理器选中它，地址照 RFC 3986 转义。
    tui.key(b"d");
    let got = logged(&mut tui, &log);
    let uri = format!(
        "file://{}/%E8%AF%B4%E6%98%8E%20%231%20100%25.md",
        home.work.display()
    );
    assert!(
        got.starts_with("gdbus call --session ")
            && got.contains("org.freedesktop.FileManager1.ShowItems")
            && got.contains(&uri),
        "{got}"
    );

    // `o`：系统给这种文件定的默认程序，交的是文件本身。
    let desktop = home.root().join("fake-share/applications/viewer.desktop");
    let opened = format!("gio launch {} {file}", desktop.display());
    tui.key(b"o");
    assert_eq!(logged(&mut tui, &log), opened);

    // 点左边头一行的路径也是打开；悬停加下划线、指针变手，挪开就去掉。
    // 列表在上面、差异在下面（窄窗口）：最下面写着文件名的那一行是差异的头一行。
    let row = lines
        .iter()
        .rposition(|l| l.contains("100%.md"))
        .expect("画出来了路径那一行");
    let row = u16::try_from(row).expect("在屏上");
    let col = (0..10)
        .find(|&c| tui.cell(row, c) == "说")
        .expect("文件名打头");
    let mouse = |button: u8, row: u16, col: u16, end: char| {
        format!("\x1b[<{button};{};{}{end}", col + 1, row + 1).into_bytes()
    };
    assert!(!tui.underlined(row, col), "平时不带下划线");
    tui.record();
    tui.key(&mouse(35, row, col, 'M'));
    assert!(tui.underlined(row, col), "悬停加下划线");
    let bytes = tui.recorded();
    let hand = b"\x1b]22;pointer\x1b\\";
    assert!(bytes.windows(hand.len()).any(|w| w == hand), "指针变手");
    tui.key(&mouse(0, row, col, 'M'));
    tui.key(&mouse(0, row, col, 'm'));
    assert_eq!(logged(&mut tui, &log), opened);
    tui.key(&mouse(35, row + 1, col, 'M'));
    assert!(!tui.underlined(row, col), "挪开就去掉");

    // 打开就会运行的：不开，改成选中，说一句。
    tui.key(b"\x1b[B");
    tui.key(b"o");
    tui.wait_for("该文件可直接运行，已在文件夹中选中");
    let got = logged(&mut tui, &log);
    assert!(
        got.starts_with("gdbus ") && got.contains(".desktop"),
        "{got}"
    );
    tui.key(b"\x1b[A");

    // 打开的程序写的字不落在界面上。
    tui.pump(Duration::from_millis(500));
    assert!(!tui.shows("JUNK"), "{}", tui.lines().join("\n"));

    // 文件不在了：说一句，不交给谁开。
    std::fs::remove_file(&file).expect("删得掉");
    tui.key(b"o");
    tui.wait_for("文件不存在：");
    tui.key(b"d");
    tui.pump(Duration::from_millis(500));
    assert_eq!(std::fs::read_to_string(&log).expect("日志"), "");
    tui.key(b"\x1b");
    tui.wait_for("写好了。");
}

/// 一直开着的假程序：进程号记进日志，测完照进程号停掉。
#[cfg(target_os = "linux")]
struct Stays(Vec<(&'static str, i32)>);

#[cfg(target_os = "linux")]
impl Stays {
    /// 换掉两个假程序、让 `gdbus` 说没有文件管理器：`gio` 起一个一直开着的子进程、自己马上退（真的 `gio launch` 就是这样）；
    /// `xdg-open` 自己一直开着。
    fn put(bin: &Path, log: &Path) -> Stays {
        let head = "#!/bin/sh\nPATH=/usr/bin:/bin\n";
        let log = log.display();
        for (name, body) in [
            ("gio", format!("{head}sleep 300 &\necho $! >> '{log}'\n")),
            (
                "xdg-open",
                format!("{head}echo $$ >> '{log}'\nexec sleep 300\n"),
            ),
            ("gdbus", "#!/bin/sh\nexit 1\n".to_string()),
        ] {
            std::fs::write(bin.join(name), body).expect("假程序");
        }
        Stays(Vec::new())
    }

    fn started(&mut self, what: &'static str, pid: &str) {
        self.0.push((what, pid.parse().expect("进程号")));
    }

    /// 还开着：退了的读不到，等着收尸的读到的是空的。
    fn alive(pid: i32) -> bool {
        std::fs::read(format!("/proc/{pid}/cmdline")).is_ok_and(|c| c.starts_with(b"sleep\0"))
    }

    /// 已经不在了的是哪几个。
    fn gone(&self) -> Vec<&'static str> {
        let gone = self.0.iter().filter(|(_, pid)| !Stays::alive(*pid));
        gone.map(|(what, _)| *what).collect()
    }
}

#[cfg(target_os = "linux")]
impl Drop for Stays {
    fn drop(&mut self) {
        use rustix::process::{Pid, Signal, kill_process};
        for (_, pid) in self.0.iter().filter(|(_, pid)| Stays::alive(*pid)) {
            let Some(pid) = Pid::from_raw(*pid) else {
                continue;
            };
            if let Err(e) = kill_process(pid, Signal::KILL) {
                eprintln!("停不掉 {pid:?}：{e}");
            }
        }
    }
}

/// 界面经 `program` 起，点链接、打开文件、打开所在的文件夹各一回，关掉终端窗口：界面退了，打开的程序都还在。
#[cfg(target_os = "linux")]
fn closing_the_window_leaves_the_programs(program: &str, args: &[&str]) {
    let home = Home::with_tools(
        Script::new([
            Play::Calls(vec![(
                "write".into(),
                serde_json::json!({"file_path": "a.md", "content": "a\n"}).to_string(),
            )]),
            Play::Says("写好了：https://example.com/page"),
        ]),
        "",
    );
    let (bin, log) = fakes(&home);
    let mut stays = Stays::put(&bin, &log);
    let share = home.root().join("fake-share").display().to_string();
    let env = [
        ("PATH", bin.to_str().expect("路径")),
        ("BROWSER", ""),
        ("XDG_DATA_HOME", &share),
        ("XDG_DATA_DIRS", &share),
        ("HISTFILE", ""),
    ];
    let mut tui = Tui::program(home.root(), &home.work, "zh_CN.UTF-8", &env, args, program);
    tui.wait_for("开放权限");
    tui.say("写一份说明");
    let lines = tui.wait_for_all(&["example.com/page"]);
    let row = lines.iter().rposition(|l| l.contains("example.com/page"));
    let row = u16::try_from(row.expect("画出来了链接")).expect("在屏上");
    let col = (0..80)
        .find(|&c| (0..4).all(|k| tui.cell(row, c + k) == ["h", "t", "t", "p"][usize::from(k)]))
        .expect("链接打头");
    for end in ['M', 'm'] {
        tui.key(format!("\x1b[<0;{};{}{end}", col + 1, row + 1).as_bytes());
    }
    stays.started("点的链接", &logged(&mut tui, &log));
    tui.say("/files");
    tui.wait_for("所在文件夹");
    tui.key(b"o");
    stays.started("打开的文件", &logged(&mut tui, &log));
    tui.key(b"d");
    stays.started("所在的文件夹", &logged(&mut tui, &log));
    assert_eq!(stays.gone(), [""; 0], "关窗口以前都开着");

    tui.hang_up();
    assert!(tui.gone_within(Duration::from_secs(10)), "界面退了");
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(stays.gone(), [""; 0], "跟着窗口一起没了的");
}

#[cfg(target_os = "linux")]
#[test]
fn closing_the_window_leaves_the_opened_programs_running() {
    closing_the_window_leaves_the_programs(env!("CARGO_BIN_EXE_miyu-tui"), &[]);
}

/// 平常界面是在 shell 里起的：关窗口时 shell 给它的每个作业发挂断信号。
#[cfg(target_os = "linux")]
#[test]
fn closing_the_window_of_a_shell_leaves_the_opened_programs_running() {
    if !support::shell::installed("bash") || !Path::new("/bin/bash").exists() {
        return;
    }
    let line = format!("'{}'; true", env!("CARGO_BIN_EXE_miyu-tui"));
    closing_the_window_leaves_the_programs("/bin/bash", &["--norc", "--noprofile", "-ic", &line]);
}
