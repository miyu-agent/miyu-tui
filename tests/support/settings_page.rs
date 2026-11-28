//! 配置页里走动的两样（从 `mod.rs` 挪来，它到了 500 行）：主菜单上挪到某一页进去，供应商页加一家自定义的。

use std::time::{Duration, Instant};

use super::{Tui, WAIT};

impl Tui {
    /// 配置页主菜单上挪到名字是 `name` 的那一项、回车进去：照选中那一行（左边的 `┃`；没有颜色可靠的、纯 ASCII 主题是行首的箭头 `❯`、`>`）认，不数第几项
    /// （2026-10-14 主菜单加了「外观」，数行的全错一位）。清单没读到以前菜单短几项，挪过头的往回找。回车以后等到那一行收掉（进了
    /// 那一页）才交回：主菜单的说明里也写着页里的字，回车那一帧晚到时接着等页里的字会当场过，后面的按键落在主菜单上。
    pub fn open_menu(&mut self, name: &str) {
        self.wait_for(name);
        let picked = |lines: &[String]| {
            lines.iter().any(|l| {
                l.split_once(['┃', '|'])
                    .map(|(_, rest)| rest)
                    .or_else(|| l.trim_start().strip_prefix(['❯', '>']))
                    .and_then(|rest| rest.split_whitespace().next())
                    == Some(name)
            })
        };
        for key in [b"j", b"k"] {
            for _ in 0..12 {
                if picked(&self.lines()) {
                    self.key(b"\r");
                    self.wait_until(&format!("进了「{name}」"), |l| !picked(l));
                    return;
                }
                self.key(key);
            }
        }
        panic!("主菜单上挪不到「{name}」：\n{}", self.lines().join("\n"));
    }

    /// 供应商页 `a` 先弹目录（「配置页」第 11a 条）：等常用的几家读到，挪到底选「自定义…」，开空的编辑窗。
    pub fn add_custom_provider(&mut self) {
        self.key(b"a");
        self.wait_for("自定义…");
        let end = Instant::now() + WAIT;
        while self.shows("正在读取…") && Instant::now() < end {
            self.pump(Duration::from_millis(50));
        }
        // 往下挪不绕回：多按几下停在最后一行。
        self.send(&b"\x1b[B".repeat(40));
        self.pump(Duration::from_millis(300));
        self.key(b"\r");
        self.wait_for("认证");
    }
}
