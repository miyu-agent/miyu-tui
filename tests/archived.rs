//! 伪终端里的端到端测试：导进来的存档（排期第 38 条，核心设计 58 第三节、SE-1 下；蓝图 `tui.md`「会话列表」第 3 条子条、
//! 「输入框」第 9 条子条）。2026-12-22 主人：迁移过来的会话直接能接着聊，不用按钮——本机的存档打开了照普通会话，输入框不写
//! 「这是存档」；说一句，核心先把它转成普通会话再照常回答（核心 ARC-2）。通讯平台的存档转不了，照旧写「这是存档」（单元测试管）。

mod support;

use miyu_session::testkit::{Play, Script};
use support::Home;

#[test]
fn a_local_archive_reads_like_a_normal_session_and_goes_on_when_spoken_to() {
    let home = Home::new(Script::new([
        Play::Says("你好呀。"),
        Play::Says("接着聊。"),
    ]));
    let mut tui = home.tui("zh_CN.UTF-8");
    tui.wait_for("开放权限");
    tui.say("在吗");
    tui.wait_for_done();
    drop(tui);
    // 这个会话当成导进来的存档（核心认会话目录里的 `imported.json`）：停了核心写进去，再起来，界面照 `--resume` 重开它（迁移完了
    // 再打开的样子）。
    home.stop_core();
    let sessions = home.data().sessions_dir();
    let dir = std::fs::read_dir(&sessions)
        .expect("有会话目录")
        .filter_map(Result::ok)
        .find(|e| e.path().is_dir())
        .expect("开了一个会话")
        .path();
    std::fs::write(
        dir.join("imported.json"),
        r#"{"archive":true,"miyu":"0.0.0","exported":"2026-11-04T00:00:00Z"}"#,
    )
    .expect("写得进去");
    home.restart_core();
    let id = dir
        .file_name()
        .expect("有编号")
        .to_string_lossy()
        .into_owned();
    let mut tui = home.tui_args("zh_CN.UTF-8", &["--resume", &id]);
    // 正文回来了、输入框写的是平常那句，不写「这是存档」。
    tui.wait_for_all(&["你好呀。", "开放权限"]);
    assert!(!tui.shows("这是存档"), "{}", tui.lines().join("\n"));
    // 只是打开、翻看：界面不替人发换级别、换模型这些，核心不转（2026-12-22 核心 ARC-2 的约定）。
    let archive = || {
        std::fs::read_to_string(dir.join("imported.json"))
            .is_ok_and(|t| t.replace(' ', "").contains(r#""archive":true"#))
    };
    tui.pump(std::time::Duration::from_millis(500));
    assert!(archive(), "打开就被转掉了");
    // 说一句：核心先转成普通会话，照常回答。
    tui.say("再说一句");
    tui.wait_for("接着聊。");
    tui.wait_for_done();
    assert!(!tui.shows("不能接着说"), "{}", tui.lines().join("\n"));
    assert!(!archive(), "说过话以后是普通会话");
    // 转换时核心先推 `resync`、界面重订补读：补读到的这一句和界面早画上的那句是同一句，只画一遍（2026-12-22 试打包时重了两遍）。
    tui.pump(std::time::Duration::from_millis(500));
    let lines = tui.lines();
    let shown = lines.iter().filter(|l| l.contains("再说一句")).count();
    assert_eq!(shown, 1, "{}", lines.join("\n"));
}
