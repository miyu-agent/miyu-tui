//! 首次引导、配置页里的粘贴（2026-11-28 lite2 转来，LiteMiyu PA-1：用户报「配置供应商密钥那步粘贴不进去」）：
//! `Ctrl+V` 读剪贴板（Linux 上多数终端里它不是终端自己的粘贴键），不括起来的一长串字当一次粘贴（Windows 上的终端都不括）。
//! 剪贴板是假的 `wl-paste`（`support::clipboard::words`），只在 Linux 上跑。

#![cfg(target_os = "linux")]

mod support;

use std::time::{Duration, Instant};

use miyu_session::testkit::{Play, Script};
use support::{Home, Tui};

/// 配好了一家、默认模型是它：接模型那一步写「已配好」（同 `tests/oobe.rs`）。
const CONFIGURED: &str = "[providers.fake]\ndriver = \"openai-chat\"\nbase_url = \"http://127.0.0.1:9/v1\"\n\n[models]\nchat = \"fake/m\"\n";

/// 一家中转站（同 `tests/settings.rs`）。
const RELAY: &str = "[models]\nchat = \"relay/cline/v4\"\n\n[providers.relay]\ndriver = \"openai-chat\"\nbase_url = \"http://relay.invalid/v1\"\n";

const DOWN: &[u8] = b"\x1b[B";

/// 起引导（剪贴板里是 `clip`），走到建人格，光标停在名字那一格（还没进编辑）。
fn to_persona_name(home: &Home, clip: &str) -> Tui {
    let path = support::clipboard::words(home, clip);
    let mut tui = home.tui_args_with(
        "zh_CN.UTF-8",
        &["--page", "oobe"],
        &[("PATH", path.as_str()), ("WAYLAND_DISPLAY", "miyu-test")],
    );
    tui.wait_for("按 Enter 开始");
    tui.key(b"\r");
    tui.wait_for("界面语言");
    tui.key(b"\r");
    tui.wait_for("你喜欢的操作方式");
    tui.key(b"\r");
    tui.wait_for("方块或乱码");
    tui.key(b"\r");
    tui.wait_for("已配置");
    tui.key(b"\r");
    tui.wait_for("希望金额以什么货币显示");
    tui.key(b"\r");
    tui.wait_for("创建人格");
    tui.pump(Duration::from_millis(300));
    tui
}

#[test]
fn ctrl_v_in_the_guide_pastes_the_clipboard_into_the_field() {
    let home = Home::unwelcomed(Script::new([Play::Says("好。")]), CONFIGURED);
    let mut tui = to_persona_name(&home, "剪贴板里的名字");
    tui.key(b"\x16");
    tui.wait_for("剪贴板里的名字");
}

#[test]
fn a_long_unbracketed_run_in_the_guide_lands_in_the_field() {
    // 终端不括起来：一口气到的一串字。原来在没进编辑的名字格上被当成按键（`j`、`k` 挪了光标），整段丢掉。
    let home = Home::unwelcomed(Script::new([Play::Says("好。")]), CONFIGURED);
    let mut tui = to_persona_name(&home, "");
    tui.send("jkjkjkjkjk一口气到的名字".as_bytes());
    tui.wait_for("jkjkjkjkjk一口气到的名字");
}

#[test]
fn ctrl_v_in_the_config_page_pastes_a_key_and_it_is_saved() {
    let home = Home::with_settings(Script::new([Play::Says("好。")]), RELAY);
    let path = support::clipboard::words(&home, "sk-test-zen\n");
    let mut tui = home.tui_args_with(
        "zh_CN.UTF-8",
        &["config"],
        &[("PATH", path.as_str()), ("WAYLAND_DISPLAY", "miyu-test")],
    );
    tui.wait_for("供应商、默认模型、模型池");
    tui.wait_for("显示");
    tui.open_menu("供应商和模型");
    tui.wait_for("cline");
    // 添加供应商：ID、地址、接口、key（同 `tests/settings.rs` 的那一条，那里 key 是括起来贴的）。
    tui.add_custom_provider();
    tui.key(b"\r");
    tui.type_text("zen");
    tui.key(b"\r");
    tui.key(DOWN);
    tui.key(DOWN);
    tui.key(b"\r");
    tui.type_text("http://zen.invalid/v1");
    tui.key(b"\r");
    tui.key(DOWN);
    tui.key(b"l");
    tui.key(DOWN);
    tui.key(DOWN);
    tui.key(b"\r");
    tui.key(b"\x16");
    tui.pump(Duration::from_millis(300));
    tui.key(b"\r");
    tui.key(b"s");
    let end = Instant::now() + support::WAIT;
    while !home.settings().contains("zen-key") {
        assert!(
            Instant::now() < end,
            "key 没贴进去、没存：\n{}\n屏幕：\n{}",
            home.settings(),
            tui.lines().join("\n")
        );
        tui.pump(Duration::from_millis(100));
    }
}
