//! 伪终端里的端到端测试：`/context` 上下文框（蓝图 `tui.md`「上下文 `/context`」）和「无工具」预设（「新会话」第 3 条，
//! 核心 P-16 下）。

mod support;

use std::time::{Duration, Instant};

use miyu_session::testkit::{Play, Script};
use support::{Home, Tui};

/// 等 `text` 从屏幕上消失。
fn until_gone(tui: &mut Tui, text: &str) {
    let end = Instant::now() + support::WAIT;
    while tui.shows(text) {
        assert!(
            Instant::now() < end,
            "「{text}」还在：\n{}",
            tui.lines().join("\n")
        );
        tui.pump(Duration::from_millis(50));
    }
}

#[test]
fn context_lists_the_parts_and_the_usage_by_purpose_once_the_session_is_open() {
    // 核心 SF-2 以后没有人格的新会话 system 是空的，明细里没有「系统提示词」：开会话时带一个有人设的人格，才有能展开的小块（人设）。
    let home = Home::new(Script::new([Play::Says("好。")]));
    home.persona(
        "mei",
        "[persona]\nname = \"小美\"\n",
        Some("你是小美，说话简短。"),
    );
    let mut tui = home.tui_with("zh_CN.UTF-8", &[("MIYU_TUI_PERSONA", "mei")]);
    tui.wait_for("开放权限");
    // 还没开会话：底栏照新会话的预览写上下文（核心 CX-1 下），`/context` 是预览、没有累计。
    let end = Instant::now() + support::WAIT;
    // 级别（「开放权限」）那一行右边是预览的上下文（用量那一格，新会话只写上下文：`用了/窗口(占比%)`，没窗口的只写用了多少）。
    let previewed = |tui: &Tui| {
        tui.lines().iter().any(|l| {
            l.contains("开放权限")
                && l.trim_end().rsplit(' ').next().is_some_and(|w| {
                    w.ends_with("%)") || w.ends_with(|c: char| c.is_ascii_digit() || c == 'k')
                })
        })
    };
    while !previewed(&tui) {
        assert!(
            Instant::now() < end,
            "底栏没写预览：\n{}",
            tui.lines().join("\n")
        );
        tui.pump(Duration::from_millis(50));
    }
    tui.say("/context");
    // 还没开会话：只有估算、没有累计。核心 SF-2 以后预览里只剩「对话」那一块，系统提示词等会话开了才有。
    tui.wait_for("估算");
    assert!(!tui.shows("累计消耗"), "{}", tui.lines().join("\n"));
    tui.key(b"\x1b");
    until_gone(&mut tui, "上下文明细");
    tui.say("在吗");
    tui.wait_for("好。");
    // 这一轮收尾了再看：没收尾时运行状态行还占着，框矮一截，最下面的「按用途」露不全（11-06 CI 偶发红「少了『主对话』」）。
    tui.wait_for_done();
    tui.say("/context");
    tui.wait_for("累计消耗");
    // 发版前 check 32 起按用途只有一行的不写合计。
    for text in ["系统提示", "对话", "缓存命中", "用途", "主对话", "次数"] {
        tui.wait_for(text);
    }
    // 小块默认收着（2026-11-11 项目主人挑的样板），回车展开：系统提示词下面是人设。
    assert!(!tui.shows("人设"), "{}", tui.lines().join("\n"));
    tui.key(b"\r");
    tui.wait_for("人设");
    tui.key(b"\x1b");
    until_gone(&mut tui, "累计消耗");
}

#[test]
fn a_session_opened_with_no_tools_says_so_and_has_no_tools() {
    let home = Home::new(Script::new([Play::Says("好。")]));
    // 核心 P-17 起「无功能」是一份出厂的真预设 `none`（原来是编号空的「无工具」）。
    let mut tui = home.tui_with("zh_CN.UTF-8", &[("MIYU_TUI_PRESET", "none")]);
    tui.wait_for("开放权限");
    tui.say("在吗");
    tui.wait_for("好。");
    // 测具的终端窄、没有侧边栏：看 `/status` 的预设那一行。
    tui.say("/status");
    // 状态框整个换上来：等到预设那一行写全了（右边框也画到了）再看。
    tui.wait_until("状态框的预设那一行", |l| {
        support::has(l, "会话 ID")
            && l.iter()
                .any(|r| r.contains("预设") && r.trim_end().ends_with('│'))
    });
    let row = tui
        .lines()
        .into_iter()
        .find(|l| l.contains("预设"))
        .unwrap_or_default();
    assert!(row.contains("无功能"), "{}", tui.lines().join("\n"));
    tui.key(b"\x1b");
    until_gone(&mut tui, "会话 ID");
    tui.say("/tool-list");
    tui.wait_for("没有能用的工具");
}
