//! 伪终端里的端到端测试：确认的抽屉接真的核心（蓝图 `tui.md`「确认和提问的抽屉」，核心 D-1）。她装一个包，核心来问；抽屉里
//! 答了经 `session.answer` 交回去，核心照办。核心 LV-1 起只剩只读、完全放开两级，完全放开下装包卸包每次都问；SEC-8 起
//! 高危命令不再问、毁灭性的直接拒，所以确认改用装包引出（原来是工作目录里的 `git clean -f`，同核心命令行测试的换法）。
//! 装包的是一件上工具面的假 `package`：跑没跑看它记下的调用。
//!
//! 只在 Unix 上跑：要 `/bin/sh`；Windows 上那时再加。
#![cfg(unix)]

mod support;

use std::sync::Arc;
use std::time::{Duration, Instant};

use miyu_kernel::tool::Access;
use miyu_session::testkit::{Play, Script};
use miyu_tool::testkit::{Act, Fake};
use support::Home;

const DOWN: &[u8] = b"\x1b[B";

/// 一件假 `package`（访问类别 `install`）：完全放开下装包每次都问人，允许了才跑，跑了记下这一次调用。
fn installer() -> Arc<Fake> {
    Fake::new(miyu_tool::PACKAGE, Access::Install, Act::Echo)
}

/// 她调一次 `package`，参数照 `args`。
fn calls(args: &serde_json::Value) -> Play {
    Play::Calls(vec![(miyu_tool::PACKAGE.into(), args.to_string())])
}

/// 她调一次 `package` 装 `kit`。
fn install() -> Play {
    calls(&serde_json::json!({"install": "kit"}))
}

/// 等到条件成立。
fn wait(tui: &mut support::Tui, what: &str, done: impl Fn() -> bool) {
    let end = Instant::now() + support::WAIT;
    while !done() {
        assert!(
            Instant::now() < end,
            "等不到：{what}\n{}",
            tui.lines().join("\n")
        );
        tui.pump(Duration::from_millis(100));
    }
}

#[test]
fn an_install_asks_and_allowing_once_lets_it_through() {
    let fake = installer();
    let script = Script::new([install(), Play::Says("装好了。")]);
    let home = Home::with_installer(script, "", fake.clone());
    let mut tui = home.tui("zh_CN.UTF-8");
    tui.wait_for("开放权限");
    tui.say("装一下");
    tui.wait_for("允许本次");
    assert!(fake.calls().is_empty(), "还没答就没跑");
    assert!(
        !tui.lines().iter().any(|l| l.contains("在问")),
        "她自己问的不写谁在问"
    );
    tui.key(b"\r");
    wait(&mut tui, "装上", || fake.calls().len() == 1);
    // 抽屉收起和回答可能在同一帧：抽屉在下面，只等到回答时读到的可能是半帧。
    tui.wait_for_instead("装好了。", "允许本次");
    assert!(
        !tui.lines().iter().any(|l| l.contains("允许本次")),
        "答了收起"
    );
}

#[test]
fn denying_with_a_reason_tells_her_and_writes_a_red_line() {
    let fake = installer();
    let script = Script::new([install(), Play::Says("好，不装了。")]);
    let home = Home::with_installer(script, "", fake.clone());
    let mut tui = home.tui("zh_CN.UTF-8");
    tui.wait_for("开放权限");
    tui.say("装一下");
    tui.wait_for("允许本次");
    // `n` 写「不允许」的理由，回车交（2026-10-22 项目主人：照提问的 `n` 补充）。
    tui.key(b"n");
    tui.type_text("别装这个");
    tui.key(b"\r");
    tui.wait_for("不允许 · 别装这个");
    tui.wait_for("好，不装了。");
    assert!(fake.calls().is_empty(), "拒了没跑");
}

#[test]
fn a_command_approval_shows_its_short_title_and_the_command() {
    // 2026-10-07 项目主人：确认时看不到具体的命令；问题行写成了「要用 shell」，应该是这条命令的短标题。
    // 完全放开下跑命令不再问（SEC-8）：假 `package` 的参数里带的 `command`、`title` 照原样进确认的 `detail`（核心 D-4 的那两格），
    // 和只读下跑命令问人时一样。
    let args = serde_json::json!({"install": "kit", "command": "git clean -f", "title": "清掉没跟踪的文件"});
    let script = Script::new([calls(&args), Play::Says("清好了。")]);
    let home = Home::with_installer(script, "", installer());
    let mut tui = home.tui("zh_CN.UTF-8");
    tui.wait_for("开放权限");
    tui.say("清一下");
    tui.wait_for("允许本次");
    let screen = tui.lines().join("\n");
    assert!(
        screen.contains("清掉没跟踪的文件"),
        "短标题当问题行：\n{screen}"
    );
    assert!(screen.contains("$ git clean -f"), "命令原文：\n{screen}");
    assert!(!screen.contains("使用 package"), "{screen}");
    // 沙盒那一套去掉了（LV-3）：不再写「沙盒外运行」。
    assert!(!screen.contains("沙盒外运行"), "{screen}");
    tui.key(b"\r");
    tui.wait_for("清好了。");
}

#[test]
fn a_destructive_command_is_refused_without_opening_the_drawer() {
    // 核心 SEC-8（2026-12-01 项目主人：不再弹「高危命令确认」）：完全放开下高危命令直接拒，不来问；抽屉一次都不开，这一轮照常
    // 往下走。真的 `shell`：拒在跑之前；后面接一句 `echo`，真跑了这一步就是成功的，被拒才是出错。核心 HZ-2（d27770b1）起高危只剩
    // 五种删东西的，原来用的 `git push --force` 不算了；换成删远端仓库，删的是不存在的账号下的仓库——万一没拦住真跑了，也只是
    // 找不到仓库，不碰任何东西（删家目录、数据根那几种在 Linux 测试里没换 HOME，没拦住就删真的，不能用）。
    let args = r#"{"command": "gh repo delete miyu-test-no-such-owner/none --yes; echo deleted", "description": "删掉远端仓库"}"#;
    let script = Script::new([
        Play::Calls(vec![("shell".into(), args.into())]),
        Play::Says("好，不删了。"),
    ]);
    let home = Home::with_tools(script, "");
    let mut tui = home.tui("zh_CN.UTF-8");
    tui.wait_for("开放权限");
    tui.say("删掉它");
    let end = Instant::now() + support::WAIT;
    while !tui.shows("好，不删了。") {
        assert!(
            !tui.shows("允许本次"),
            "不该来问：\n{}",
            tui.lines().join("\n")
        );
        assert!(
            Instant::now() < end,
            "等不到回答：\n{}",
            tui.lines().join("\n")
        );
        tui.pump(Duration::from_millis(20));
    }
    assert!(!tui.shows("允许本次"), "{}", tui.lines().join("\n"));
    // 被拒的一步照别的出错的画（核心回 `status: denied`）。
    tui.wait_for("删掉远端仓库 · 1 err");
}

#[test]
fn ask_user_opens_the_question_drawer_and_the_answers_reach_her() {
    // 核心 D-2：她调 ask_user，核心推 `question.asked`；抽屉里答了经 `session.answer` 交回去，结果写进正文。
    let args = serde_json::json!({"questions": [
        {"header": "语言", "question": "用哪种语言写？", "options": [
            {"label": "Rust（推荐）", "description": "和仓库一样", "preview": "fn main() {}"},
            {"label": "Python"}]},
        {"header": "测试", "question": "要不要写测试？", "options": [{"label": "要"}, {"label": "不要"}]}
    ]})
    .to_string();
    let script = Script::new([
        Play::Calls(vec![("ask_user".into(), args)]),
        Play::Says("好，照你说的写。"),
    ]);
    // 不收起时间线：回答接在「提问」那一步下面，这一段收起时跟着收（「确认和提问的抽屉」第 6 条，2026-10-11 项目主人）。
    let home = Home::with_tools(script, "[tui]\ntimeline_fold = false\n");
    let mut tui = home.tui("zh_CN.UTF-8");
    tui.wait_for("开放权限");
    tui.say("帮我写个小工具");
    tui.wait_for("用哪种语言写？");
    tui.wait_for("fn main() {}");
    // 第一道选第一项（Enter），跳到第二道；按 n 补一句，再选「不要」（数字 2），到「确认」页交。
    tui.key(b"\r");
    tui.wait_for("要不要写测试？");
    tui.key(b"n");
    tui.type_text("以后再说");
    tui.key(b"\r");
    tui.key(b"2");
    tui.wait_for("测试：不要");
    tui.key(b"\r");
    tui.wait_for("好，照你说的写。");
    // 回答不进时间线，照你说的话的样子另起一块（2026-10-26 项目主人）：头一行「你回答了 N 个问题」，下面一问一答——问题原文、
    // 「→ 回答」，短名不写（2026-12-07 主人：「提问，选择了回答之后显示的不是问题和回答」）。等到都画出来再看。
    let screen = tui
        .wait_for_all(&[
            "┃ 你回答了 2 个问题",
            "┃ 用哪种语言写？",
            "┃ → Rust（推荐）",
            "┃ 要不要写测试？",
            "┃ → 不要（补充：以后再说）",
        ])
        .join("\n");
    assert!(!screen.contains("语言 → "), "短名不写：{screen}");
}

#[test]
fn the_same_call_id_in_a_new_session_still_asks() {
    // 调用编号只在一个会话里唯一：前一个会话了结过的 `call_…`，`/new` 以后新会话又问同一个编号，照样开抽屉
    // （2026-10-07 项目主人报：接上旧会话、`/new` 以后让她在沙盒外跑一条 echo，没弹确认，看着卡住了）。
    let fake = installer();
    let script = Script::new([
        install(),
        Play::Says("装好了。"),
        install(),
        Play::Says("又装好了。"),
    ]);
    let home = Home::with_installer(script, "", fake.clone());
    let mut tui = home.tui("zh_CN.UTF-8");
    tui.wait_for("开放权限");
    tui.say("装一下");
    tui.wait_for("允许本次");
    tui.key(b"\r");
    tui.wait_for("装好了。");
    assert_eq!(fake.calls().len(), 1, "第一个装上了");
    tui.say("/new");
    tui.pump(Duration::from_millis(300));
    tui.say("装一下");
    tui.wait_for("允许本次");
    tui.key(b"\r");
    wait(&mut tui, "第二个装上", || fake.calls().len() == 2);
    tui.wait_for("又装好了。");
}

/// 切过去的会话里以前答过的题（review，2026-10-11）：补发时照主会话的办，答案照样接在「提问」那一步下面。原来补发期间
/// 看着的还是原来那个会话，切过去的那个被当成子代理问的：答案不写进正文，还闪开抽屉、弹「在等你」。
#[test]
fn switching_to_a_session_with_an_answered_question_draws_the_answer() {
    let args = serde_json::json!({"questions": [
        {"header": "语言", "question": "用哪种语言写？", "options": [{"label": "Rust"}, {"label": "Python"}]}
    ]})
    .to_string();
    let script = Script::new([
        Play::Calls(vec![("ask_user".into(), args)]),
        Play::Says("好，用 Rust。"),
        Play::Says("另一个会话的回答。"),
    ]);
    let home = Home::with_tools(script, "[tui]\ntimeline_fold = false\n");
    let mut tui = home.tui("zh_CN.UTF-8");
    tui.wait_for("开放权限");
    tui.say("帮我写个小工具");
    tui.wait_for("用哪种语言写？");
    tui.key(b"\r");
    tui.wait_for("┃ → Rust");
    tui.key(b"\r");
    tui.wait_for("好，用 Rust。");
    tui.say("/new");
    tui.pump(Duration::from_millis(200));
    tui.say("另开一个");
    tui.wait_for("另一个会话的回答。");
    tui.say("/sessions");
    tui.wait_for("2 个");
    tui.key(DOWN);
    tui.key(b"\r");
    tui.wait_for("好，用 Rust。");
    tui.wait_for_all(&["┃ 用哪种语言写？", "┃ → Rust"]);
    assert!(
        !tui.lines().iter().any(|l| l.contains("在问")),
        "{}",
        tui.lines().join("\n")
    );
}

#[test]
fn page_up_with_a_drawer_open_scrolls_the_body_and_the_drawer_steps_aside() {
    // 「确认和提问的抽屉」第 4a 条（2026-10-26 项目主人：有确认框时 PgUp、PgDn 翻不了页；往上翻是要看正文，抽屉不用钉在底下）。
    let long: &'static str = Box::leak(
        (1..=60)
            .map(|n| format!("第{n}行"))
            .collect::<Vec<_>>()
            .join("\n\n")
            .into_boxed_str(),
    );
    let fake = installer();
    let script = Script::new([Play::Says(long), install(), Play::Says("装好了。")]);
    let home = Home::with_installer(script, "", fake.clone());
    let mut tui = home.tui("zh_CN.UTF-8");
    tui.wait_for("开放权限");
    tui.say("说长一点");
    tui.wait_at_bottom_for("第60行");
    tui.say("装一下");
    tui.wait_for("允许本次");
    // PgUp 翻正文：抽屉让开。
    tui.key(b"\x1b[5~");
    tui.key(b"\x1b[5~");
    let end = Instant::now() + support::WAIT;
    while tui.shows("允许本次") {
        assert!(
            Instant::now() < end,
            "抽屉没让开：\n{}",
            tui.lines().join("\n")
        );
        tui.pump(Duration::from_millis(50));
    }
    assert!(
        !tui.shows("第60行"),
        "翻上去了：\n{}",
        tui.lines().join("\n")
    );
    // 抽屉让开了也照开着办：框下面那一行（写权限级别的那一行）不画回来（2026-12-07 主人：「是我向上滚，就又会出现
    // footer」「这容易误触」）。
    tui.pump(Duration::from_millis(200));
    assert!(
        !tui.shows("开放权限"),
        "框下面那一行不回来：\n{}",
        tui.lines().join("\n")
    );
    // 回到底部：抽屉回来，还能答；答完框下面那一行回来。
    tui.key(b"\x1b[1;5F");
    tui.wait_for("允许本次");
    tui.key(b"\r");
    wait(&mut tui, "装上", || fake.calls().len() == 1);
    tui.wait_for("开放权限");
}

/// 侧边栏「最近会话」（「后台命令、子代理和侧边栏」第 7 条，反馈第 21 条）：在问人的那个会话写黄色的 `?`（核心 SL-1 的
/// `waiting`）。会话二里她装包、等人答；点侧边栏切回会话一，会话二那一行是 `?`。
#[test]
fn a_session_waiting_for_an_answer_shows_a_question_mark_in_the_sidebar() {
    let fake = installer();
    let script = Script::new([Play::Says("answer-one"), install()]);
    let home = Home::with_installer(script, "", fake.clone());
    let mut tui = home.tui_wide("zh_CN.UTF-8", 140);
    tui.wait_for("开放权限");
    tui.say("topic-one");
    tui.wait_for("answer-one");
    tui.say("/new");
    tui.say("topic-two");
    tui.wait_for("允许本次");
    // 点侧边栏里的会话一切回去：会话二留着等人。
    let side = |lines: &[String], word: &str| {
        lines
            .iter()
            .position(|l| l.find(word).is_some_and(|at| at > 100))
    };
    let lines = tui.lines();
    let row = side(&lines, "topic-one").expect("列着会话一");
    let col = lines[row].find("topic-one").expect("在") + 1;
    tui.key(format!("\x1b[<0;{col};{}M\x1b[<0;{col};{}m", row + 1, row + 1).as_bytes());
    tui.wait_for("answer-one");
    let end = Instant::now() + support::WAIT;
    loop {
        let lines = tui.lines();
        let waiting = side(&lines, "topic-two").is_some_and(|r| lines[r].contains("? topic-two"));
        if waiting {
            break;
        }
        assert!(
            Instant::now() < end,
            "等不到 `? topic-two`：\n{}",
            lines.join("\n")
        );
        tui.pump(Duration::from_millis(100));
    }
    assert!(fake.calls().is_empty(), "没答，没跑");
}

/// 抽屉跟着正文滚（「确认和提问的抽屉」第 4a 条，2026-10-27 项目主人：滚一格抽屉就消失再出现，Claude Code 能无级滚动）：
/// 在正文上滚轮往上一格，抽屉往下滑三行、还看得见；往下一格滑回来；已经在最底下再往下滚，抽屉不动。
#[test]
fn the_drawer_slides_with_the_wheel_instead_of_vanishing() {
    let script = Script::new([install(), Play::Says("装好了。")]);
    let home = Home::with_installer(script, "", installer());
    let mut tui = home.tui("zh_CN.UTF-8");
    tui.wait_for("开放权限");
    tui.say("装一下");
    tui.wait_for("允许本次");
    let row = |lines: &[String], word: &str| lines.iter().position(|l| l.contains(word));
    let before = tui.lines();
    let wheel = |up: bool| format!("\x1b[<{};10;3M", if up { 64 } else { 65 });
    tui.key(wheel(true).as_bytes());
    let slid = tui.lines();
    assert_eq!(
        row(&slid, "允许本次"),
        row(&before, "允许本次").map(|r| r + 3),
        "往下滑三行、还看得见：\n{}",
        slid.join("\n")
    );
    assert!(
        row(&slid, "Esc ×2").is_none(),
        "底下那几行滑出去了：\n{}",
        slid.join("\n")
    );
    tui.key(wheel(false).as_bytes());
    let back = tui.lines();
    assert_eq!(row(&back, "允许本次"), row(&before, "允许本次"), "滑回来");
    assert!(row(&back, "Esc ×2").is_some(), "{}", back.join("\n"));
    // 已经在最底下再往下滚：抽屉不动（原来一滚就让开、下一帧又出来，闪一下）。
    tui.send(wheel(false).as_bytes());
    for _ in 0..10 {
        tui.pump(std::time::Duration::from_millis(15));
        assert!(
            tui.shows("Esc ×2"),
            "在底下往下滚，抽屉不让开：\n{}",
            tui.lines().join("\n")
        );
    }
}
