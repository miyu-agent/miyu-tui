//! 经 Miyu.app 弹通知（`mac_app.rs`）：假的应用包、假的 `osascript` 都是临时目录里的脚本（测试里只许拉起临时目录的程序，
//! `system::guard`），各自把进程号和收到的记下来。

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::{ANSWER, LINGER, MacApp, Setup, wait};

/// 等一件事最多等这么久。
const PATIENCE: Duration = Duration::from_secs(15);
/// 测「一直不回应」时把时限改短。
const SHORT: Duration = Duration::from_millis(400);

const DECLARED: &str = "<plist><dict><key>MiyuNotify</key><integer>1</integer></dict></plist>";

struct Fake {
    dir: PathBuf,
}

impl Fake {
    /// 应用包里的程序记下进程号和标准输入那一份，再跑 `then` 那几行 `sh`。
    fn new(name: &str, plist: &str, then: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("miyu-app-{}-{name}", std::process::id()));
        drop(std::fs::remove_dir_all(&dir));
        let fake = Self { dir };
        let contents = fake.app().join("Contents");
        std::fs::create_dir_all(contents.join("MacOS")).expect("假程序的目录");
        std::fs::write(contents.join("Info.plist"), plist).expect("假程序的目录");
        let (dir, program) = (fake.dir.display(), fake.program());
        script(
            &program,
            &format!("{{ printf '%s ' $$; cat; echo; }} >> '{dir}/asked'\n{then}"),
        );
        // `osascript` 的参数里有换行：一条记一个文件。
        script(
            &fake.osascript(),
            &format!(
                "printf '%s' \"$2\" > '{dir}/back.tmp'$$; mv '{dir}/back.tmp'$$ '{dir}/back.'$$"
            ),
        );
        fake
    }

    fn app(&self) -> PathBuf {
        self.dir.join("Miyu.app")
    }

    fn program(&self) -> PathBuf {
        self.app().join("Contents/MacOS/miyu-applet")
    }

    fn osascript(&self) -> PathBuf {
        self.dir.join("fake-osascript")
    }

    fn mac(&self, answer: Duration) -> MacApp {
        MacApp::fake(&self.app(), &self.osascript(), answer)
    }

    /// 应用包收到的：进程号和那一份 JSON，照先后。
    fn asked(&self) -> Vec<(i32, serde_json::Value)> {
        std::fs::read_to_string(self.dir.join("asked"))
            .unwrap_or_default()
            .lines()
            .filter_map(|line| {
                let (pid, json) = line.split_once(' ')?;
                Some((pid.parse().ok()?, serde_json::from_str(json).ok()?))
            })
            .collect()
    }

    /// 退回的那几条的脚本，照字排。
    fn back(&self) -> Vec<String> {
        let mut back: Vec<String> = std::fs::read_dir(&self.dir)
            .expect("假程序的目录")
            .filter_map(|e| Some(e.ok()?.path()))
            .filter(|p| {
                let name = p.file_name().expect("假程序的目录").to_string_lossy();
                name.starts_with("back.") && !name.starts_with("back.tmp")
            })
            .map(|p| std::fs::read_to_string(p).expect("假程序的目录"))
            .collect();
        back.sort();
        back
    }

    /// 还没收尸的应用程序（僵尸也算）。
    fn alive(&self) -> Vec<i32> {
        let mut pids: Vec<i32> = self.asked().into_iter().map(|(pid, _)| pid).collect();
        pids.retain(|&pid| {
            rustix::process::Pid::from_raw(pid)
                .is_some_and(|pid| rustix::process::test_kill_process(pid).is_ok())
        });
        pids
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        for pid in self.alive() {
            if let Some(pid) = rustix::process::Pid::from_raw(pid) {
                // 自己先退了的不管。
                if rustix::process::kill_process(pid, rustix::process::Signal::KILL).is_err() {}
            }
        }
        drop(std::fs::remove_dir_all(&self.dir));
    }
}

/// 写一个脚本，等到它起得来：别的测试同一刻在起进程时，刚写的文件会有一小会儿「正在写」。
fn script(file: &Path, body: &str) {
    use std::os::unix::fs::PermissionsExt;
    let text = format!("#!/bin/sh\n[ \"$1\" = --ready ] && exit 0\n{body}\n");
    std::fs::write(file, text).expect("假程序的目录");
    std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o755)).expect("假程序的目录");
    until("脚本起得来", || {
        std::process::Command::new(file)
            .arg("--ready")
            .status()
            .is_ok_and(|s| s.success())
    });
}

fn until(what: &str, mut fine: impl FnMut() -> bool) {
    let end = Instant::now() + PATIENCE;
    while !fine() {
        assert!(Instant::now() < end, "等不到：{what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// 界面退出，等排着的都交完；交回等了多久。
fn finish(mut mac: MacApp) -> Duration {
    let from = Instant::now();
    if let Some(done) = mac.close() {
        wait(&done, PATIENCE);
    }
    from.elapsed()
}

#[test]
fn a_shown_notice_pops_up_once_and_the_helper_is_reaped() {
    let fake = Fake::new("shown", DECLARED, "echo shown");
    let mut mac = fake.mac(ANSWER);
    let title = "说\"好\"\\ '小美' $(id)";
    let body = "第一行\n第二行 🎉";
    let picture = fake.dir.join("头像.png");
    mac.show(title, body, Some(picture.clone()), Some("s-1"));
    until("收尸", || {
        !fake.asked().is_empty() && fake.alive().is_empty()
    });
    finish(mac);
    let asked = fake.asked();
    assert_eq!(asked.len(), 1);
    assert_eq!(
        asked[0].1,
        serde_json::json!({
            "v": 1, "title": title, "body": body, "image": picture.to_str(),
            "activate": "com.apple.Terminal", "tag": format!("miyu-{}-1-s-1", std::process::id()),
        })
    );
    assert!(fake.back().is_empty(), "弹过了，不再退回");
}

/// 没有 `MiyuNotify` 的老版本会当成平常启动、打开浏览器：绝不能叫。没有应用包的同样直接退回。
#[test]
fn without_the_key_or_the_app_only_osascript_is_used() {
    let old = Fake::new("old", "<plist><dict></dict></plist>", "echo shown");
    let mut mac = old.mac(ANSWER);
    mac.show("Miyu", "说\"好\"", None, None);
    finish(mac);
    until("退回", || !old.back().is_empty());
    assert_eq!(
        old.back(),
        [r#"display notification "说\"好\"" with title "Miyu""#]
    );
    assert!(old.asked().is_empty(), "没有键的绝不能叫");

    let none = Fake::new("none", DECLARED, "echo shown");
    std::fs::remove_dir_all(none.app()).unwrap();
    let mut mac = none.mac(ANSWER);
    mac.show("Miyu", "回答完了", None, None);
    finish(mac);
    until("退回", || none.back().len() == 1);
}

/// 没说交到了就退的（退出码是几都一样）、印了一半的、起不来的：退回，只弹一遍。
#[test]
fn a_helper_that_fails_falls_back_once() {
    let ways = [
        ("exit", "echo 出错 >&2; exit 1"),
        ("usage", "exit 2"),
        ("quiet", "exit 0"),
        ("half", "printf sho"),
        ("closed", "exec 1>&-; exec sleep 600"),
        ("deaf", "exit 1 # 不读标准输入"),
    ];
    for (name, then) in ways {
        let fake = Fake::new(name, DECLARED, then);
        if name == "deaf" {
            script(&fake.program(), "exit 1");
        }
        let mut mac = fake.mac(ANSWER);
        // 正文大过管道装得下的：它不读的话写到一半就断。
        mac.show("Miyu", &"好".repeat(30_000), None, None);
        assert!(finish(mac) < ANSWER, "{name}：退了就退回，不等满时限");
        until(name, || !fake.back().is_empty());
        assert_eq!(fake.back().len(), 1, "{name}");
        assert!(fake.alive().is_empty(), "{name}：结束了、收了尸");
    }
    let broken = Fake::new("broken", DECLARED, "echo shown");
    std::fs::write(broken.program(), "不是程序").unwrap();
    std::fs::set_permissions(
        broken.program(),
        std::os::unix::fs::PermissionsExt::from_mode(0o644),
    )
    .unwrap();
    let mut mac = broken.mac(ANSWER);
    mac.show("Miyu", "回答完了", None, None);
    finish(mac);
    until("起不来的退回", || broken.back().len() == 1);
}

/// 一直不回应的（不读也不说、印了一半就停住）到时结束、退回；排在后面的不一条条再等满时限。
#[test]
fn a_silent_helper_is_ended_and_the_ones_behind_it_do_not_wait() {
    for (name, then) in [("silent", ""), ("stuck-half", "printf sho")] {
        let fake = Fake::new(name, DECLARED, &format!("{then}\nexec sleep 600"));
        let mut mac = fake.mac(SHORT);
        for n in 0..10 {
            mac.show("Miyu", &format!("第 {n} 条"), None, None);
        }
        until("都退回", || fake.back().len() == 10);
        let took = finish(mac);
        assert!(took < SHORT * 3, "{took:?}");
        let mut each = fake.back();
        each.dedup();
        assert_eq!(each.len(), 10, "一条只弹一遍");
        assert!(fake.asked().len() < 10, "后面的没再一条条试");
        assert!(fake.alive().is_empty());
    }
    assert_eq!(ANSWER, Duration::from_secs(5), "约定的时限");
}

/// 它连标准输入都不读：写的那一头卡住，照样到时退回。
#[test]
fn a_helper_that_never_reads_does_not_block_the_queue() {
    let fake = Fake::new("unread", DECLARED, "");
    script(&fake.program(), "exec sleep 600");
    let mut mac = fake.mac(SHORT);
    let from = Instant::now();
    mac.show("Miyu", &"好".repeat(200_000), None, None);
    assert!(from.elapsed() < SHORT, "界面不等");
    until("退回", || fake.back().len() == 1);
    assert!(finish(mac) < PATIENCE);
}

/// 很多条连着来：一条不丢、只弹一遍。等人点的程序一个都不结束，也不越堆越多：满了的退回，有退了的再经它弹。
#[test]
fn a_burst_keeps_every_notice_and_never_ends_a_shown_helper() {
    let fake = Fake::new("burst", DECLARED, "echo shown\nexec sleep 600");
    let mut mac = fake.mac(ANSWER);
    let from = Instant::now();
    for n in 0..30 {
        mac.show("Miyu", &format!("第 {n} 条"), None, None);
    }
    assert!(from.elapsed() < Duration::from_secs(1), "界面不等");
    until("都弹了", || fake.asked().len() + fake.back().len() == 30);
    let asked = fake.asked();
    for (n, (_, json)) in asked.iter().enumerate() {
        assert_eq!(json["body"], format!("第 {n} 条"), "照先后");
    }
    let alive = fake.alive();
    assert_eq!(alive.len(), LINGER, "弹出来的都还在等人点");
    // 退了一个（点了、关了）：收尸，下一条又经它弹。
    let first = rustix::process::Pid::from_raw(alive[0]).unwrap();
    rustix::process::kill_process(first, rustix::process::Signal::TERM).unwrap();
    until("收尸", || fake.alive().len() == LINGER - 1);
    mac.show("Miyu", "又一条", None, None);
    until("又经它弹", || fake.asked().len() == LINGER + 1);
    finish(mac);
    assert_eq!(fake.back().len(), 30 - LINGER);
    assert_eq!(fake.alive().len(), LINGER, "界面退出以后还在");
}

/// 很多条都马上退的：全经它弹，一条都不退回。
#[test]
fn a_burst_of_quick_helpers_never_falls_back() {
    let fake = Fake::new("quick", DECLARED, "echo shown");
    let mut mac = fake.mac(ANSWER);
    (0..40).for_each(|n| mac.show("Miyu", &format!("{n}"), None, None));
    until("都交到", || fake.asked().len() == 40);
    finish(mac);
    assert!(fake.back().is_empty());
    until("收尸", || fake.alive().is_empty());
}

/// 用着用着装上、升级、删掉的：每一条照当时的样子，删掉了退回。
#[test]
fn the_app_can_appear_and_vanish_while_running() {
    let fake = Fake::new("vanish", "", "echo shown");
    let mut mac = fake.mac(ANSWER);
    mac.show("Miyu", "一", None, None);
    until("还不支持的退回", || fake.back().len() == 1);
    std::fs::write(fake.app().join("Contents/Info.plist"), DECLARED).unwrap();
    mac.show("Miyu", "二", None, None);
    until("升级以后经它弹", || fake.asked().len() == 1);
    std::fs::remove_dir_all(fake.app()).unwrap();
    mac.show("Miyu", "三", None, None);
    until("删掉以后退回", || fake.back().len() == 2);
    finish(mac);
    assert_eq!((fake.asked().len(), fake.back().len()), (1, 2));
}

/// 界面退出时还排着的：等得到交完；一直不回应的最多等一个时限，退回照样发出去。
#[test]
fn nothing_is_lost_when_the_program_exits_right_away() {
    let slow = Fake::new("slow", DECLARED, "sleep 0.3\necho shown");
    let mut mac = slow.mac(ANSWER);
    mac.show("Miyu", "一", None, None);
    mac.show("Miyu", "二", None, None);
    finish(mac);
    assert_eq!((slow.asked().len(), slow.back().len()), (2, 0));

    let silent = Fake::new("exit-silent", DECLARED, "exec sleep 600");
    let mut mac = silent.mac(SHORT);
    (0..3).for_each(|n| mac.show("Miyu", &format!("{n}"), None, None));
    assert!(finish(mac) < SHORT * 4);
    until("都退回", || silent.back().len() == 3);
    assert!(finish(silent.mac(ANSWER)) < SHORT, "一条都没弹过的不等");
}

/// 没有应用包、`osascript` 又卡住：等着等着界面退出的，最多再等 1 秒。
#[test]
fn a_stuck_osascript_does_not_hold_the_exit() {
    let fake = Fake::new("stuck-back", "", "");
    let script_of = |name: &str| fake.dir.join(name);
    script(
        &fake.osascript(),
        &format!("touch '{}'; exec sleep 8", script_of("started").display()),
    );
    let mut mac = fake.mac(ANSWER);
    mac.show("Miyu", "一", None, None);
    until("起了", || script_of("started").exists());
    let took = finish(mac);
    assert!(took < super::LAST * 2, "{took:?}");
}

/// 丢掉界面那一头不等；[`super::settle`] 才等。
#[test]
fn dropping_leaves_the_waiting_to_settle() {
    let fake = Fake::new("settle", DECLARED, "sleep 0.5\necho shown");
    let mut mac = fake.mac(ANSWER);
    mac.show("Miyu", "一", None, None);
    let from = Instant::now();
    drop(mac);
    assert!(from.elapsed() < Duration::from_millis(300), "丢掉时不等");
    super::settle();
    assert_eq!((fake.asked().len(), fake.back().len()), (1, 0));
    assert!(from.elapsed() >= Duration::from_millis(400), "收工时等到了");
}

/// 测试防护对这条路同样有效：临时目录以外的程序当场崩，不拉起。
#[test]
fn the_guard_stops_a_program_outside_the_test_directories() {
    let outside = std::panic::catch_unwind(|| {
        super::helper::deliver(Path::new("/bin/sh"), Vec::new(), SHORT);
    });
    assert!(outside.is_err());
    // 单元测试里不去认这台机器上装着的应用包。
    assert!(MacApp::here(&|_| None).is_none());
    let setup = Setup {
        apps: Vec::new(),
        activate: None,
        osascript: "/bin/sh".into(),
        answer: SHORT,
    };
    let notice = super::Notice {
        title: "Miyu".into(),
        body: String::new(),
        image: None,
        tag: "t".into(),
    };
    let back = std::panic::catch_unwind(|| setup.fall_back(&notice).is_some());
    assert!(back.is_err());
    // 弹的时候就崩在叫的这个线程里，不等后台线程：测试才一定红。
    let shown =
        std::panic::catch_unwind(|| MacApp::new(setup.clone()).show("Miyu", "", None, None));
    assert!(shown.is_err());
}

/// `Notifier` 走系统通知时经它弹；弹不弹照旧由 `plan` 定。
#[test]
fn the_notifier_sends_system_notices_through_the_app() {
    use crate::notify::{Event, Notifier};
    let fake = Fake::new("notifier", DECLARED, "echo shown");
    let config = crate::config::Config::builtin().unwrap();
    let mut look = config.notify.clone();
    look.sound = false;
    let var = |name: &str| (name == "TERM").then(|| "xterm-256color".to_string());
    let mut n = Notifier::new(look, config.text.notify.clone(), var, None);
    n.mac_app = Some(fake.mac(ANSWER));
    n.focus(true);
    n.tell(Event::Replied);
    n.focus(false);
    n.about(Some("修登录页".into()), None);
    n.tell(Event::Asking);
    n.tell_finished((Some("早报".into()), None), "回答完了", "s-2".into());
    until("两条", || fake.asked().len() == 2);
    let (first, second) = (&fake.asked()[0].1, &fake.asked()[1].1);
    assert_eq!(first["body"], "修登录页：等你回答");
    assert_eq!(second["body"], "早报：回答完了");
    assert!(second["tag"].as_str().unwrap().ends_with("-s-2"));
    assert!(n.outbox().is_empty() && fake.back().is_empty());
}
