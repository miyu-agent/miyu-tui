//! 挂载位的配置（蓝图 `tui.md`「挂载位」第 2 条，反馈 1102 第 13 条）：终端软件包清单里每个多件挂载位一项记录列表
//! （`tui.side` 这种，配置页不画），一条一个部件：名字、显不显示、最多几行。这里只管读和排先后，不知道有哪些部件：出厂的
//! 先后由画那一处交进来。

use serde_json::Value;

/// 配置里写的一条。
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(test, derive(serde::Deserialize))]
pub struct Slot {
    /// 部件名（`recent`、`pkg:<包>/<块>` 这种）。
    pub part: String,
    /// 显示，没写的显示（开关正着说，核心 UX-1；原来是 `hidden`，2026-11-18 发版前改，不认旧写法）。
    #[cfg_attr(test, serde(default = "shown"))]
    pub shown: bool,
    /// 最多显示几行；0 是不限。
    #[cfg_attr(test, serde(default))]
    pub rows: u16,
}

crate::from_json::record! { Slot { part, shown(default = shown), rows(default) } }

fn shown() -> bool {
    true
}

/// 侧边栏出厂的部件名，照出厂的先后（「挂载位」第 4 条，画在 `ui/sidebar/parts.rs`）：配置里没写到的照它接在后面，包的块
/// （`ui/sidebar/blocks.rs`）再接在它们后面。跳转消息在
/// 最近会话上面（发版前 check 第 22 条，2026-11-09 项目主人）；文件修改接在跳转消息后面（发版前 check 9，2026-11-13）。
pub const SIDE_PARTS: [&str; 9] = [
    "avatar", "session", "cwd", "context", "usage", "loops", "jump", "files", "recent",
];

/// 侧边栏那一项在终端软件包里的名字（`[settings.side]`）。
pub const SIDE_KEY: &str = "tui.side";

/// 底栏左段出厂的部件名（「挂载位」第 4 条，SL-2，画在 `ui/footer.rs`）：权限级别、模型。
pub const FOOTER_LEFT: [&str; 2] = ["level", "model"];

/// 底栏右段出厂的部件名：用量那一格（环、累计、花费，排期第 22 条；原来另有 `context`，2026-11-03 并进来）。包的块
/// （`pkg:<包>/<块>`）没写进配置的照「界面块」第 2 条在它前面、挤的时候最先丢（`ui/footer/right.rs`）。
pub const FOOTER_RIGHT: [&str; 1] = ["usage"];

/// 底栏那一项在终端软件包里的名字（`[settings.footer]`）。
pub const FOOTER_KEY: &str = "tui.footer";

/// 正文顶上出厂的部件名（「挂载位」第 4 条，排期第 16 条）：往上翻过时钉着的你说的那句话。
pub const TOP_PARTS: [&str; 1] = ["prompt"];

/// 正文顶上那一项在终端软件包里的名字（`[settings.top]`）。
pub const TOP_KEY: &str = "tui.top";

/// 输入框上面那一块出厂的部件名（「挂载位」第 4 条 SL-2）：没有。原来出厂挂待办，待办 2026-12-09 撤了（核心撤了
/// `todowrite`）；挂载位留着等包的块（主人定）。
pub const ABOVE_PARTS: [&str; 0] = [];

/// 输入框上面那一项在终端软件包里的名字（`[settings.above]`）。
pub const ABOVE_KEY: &str = "tui.above";

/// 读 `config.get` 交回的 `key` 那一项：认不得的条目跳过，没写、读不成的是空的（照出厂的画）。
pub fn read(got: &Value, key: &str) -> Vec<Slot> {
    got["items"][key]["value"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| crate::from_json::from_value::<Slot>(item.clone()).ok())
        .filter(|slot| !slot.part.is_empty())
        .collect()
}

/// 包的块的部件名打头的那一截（「挂载位」第 6 条，SL-4）：`pkg:<包编号>/<块编号>`。
pub const PACKAGE: &str = "pkg:";

/// 包 `package` 的块 `id` 当部件时叫什么。
pub fn package_part(package: &str, id: &str) -> String {
    format!("{PACKAGE}{package}/{id}")
}

/// 照配置排出这一处要画的部件：写了的照写的先后（不显示的去掉），没写到的照 `known` 的先后接在后面（`known` 是这一刻挂得上的：
/// 出厂部件，后面接这一刻推来的包的块）；交回（部件名，最多几行），连同配置里写了、`known` 里没有的名字（不画，提示一次）。
/// 同一个名字写了两遍的照第一条。`pkg:` 打头的不在 `known` 里只是这一刻没有（扩展还没推来、程序没跑、没装），不画也不算不认识。
pub fn arrange<'a>(known: &[&'a str], config: &[Slot]) -> (Vec<(&'a str, u16)>, Vec<String>) {
    let mut out = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    let mut unknown = Vec::new();
    for slot in config {
        if seen.contains(&slot.part.as_str()) {
            continue;
        }
        match known.iter().find(|name| **name == slot.part) {
            Some(name) => {
                seen.push(name);
                if slot.shown {
                    out.push((*name, slot.rows));
                }
            }
            None if slot.part.starts_with(PACKAGE) => {}
            None => unknown.push(slot.part.clone()),
        }
    }
    out.extend(
        known
            .iter()
            .filter(|name| !seen.contains(name))
            .map(|name| (*name, 0)),
    );
    (out, unknown)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{SIDE_KEY, Slot, arrange, read};

    fn slot(part: &str, shown: bool, rows: u16) -> Slot {
        Slot {
            part: part.into(),
            shown,
            rows,
        }
    }

    #[test]
    fn written_ones_go_first_hidden_ones_drop_and_the_rest_follow_in_factory_order() {
        let known = ["avatar", "session", "cwd", "recent"];
        let config = [
            slot("recent", true, 8),
            slot("avatar", false, 0),
            slot("nope", true, 0),
            slot("recent", true, 3),
        ];
        let (parts, unknown) = arrange(&known, &config);
        assert_eq!(parts, [("recent", 8), ("session", 0), ("cwd", 0)]);
        assert_eq!(unknown, ["nope"], "不认识的不画、交回去提示");
        let (parts, unknown) = arrange(&known, &[]);
        assert_eq!(parts.len(), 4, "没配的照出厂");
        assert!(unknown.is_empty());
    }

    #[test]
    fn the_record_list_is_read_from_config_get_and_bad_items_are_skipped() {
        let got = json!({"items": {SIDE_KEY: {"value": [
            {"part": "recent", "rows": 8},
            {"part": "avatar", "shown": false},
            {"part": "cwd", "shown": true},
            {"shown": false},
            "recent"
        ]}}});
        assert_eq!(
            read(&got, SIDE_KEY),
            [
                slot("recent", true, 8),
                slot("avatar", false, 0),
                slot("cwd", true, 0)
            ],
            "开关正着说：没写的显示，`shown = false` 的不显示"
        );
        assert!(read(&json!({}), SIDE_KEY).is_empty(), "旧核心没这一项");
    }

    /// 包的块（「挂载位」第 6 条）：扩展还没推来、程序没跑、没装的 `pkg:` 名字不画，也不当不认识的提示。
    #[test]
    fn package_parts_that_are_not_here_now_are_not_unknown() {
        let config = [slot("pkg:ci/builds", true, 0), slot("nope", true, 0)];
        let (parts, unknown) = arrange(&["cwd"], &config);
        assert_eq!(parts, [("cwd", 0)]);
        assert_eq!(unknown, ["nope"]);
    }

    /// 开关正着说（2026-11-18）：`shown = false` 的不画，没写的照画。
    #[test]
    fn a_part_written_with_shown_false_is_not_drawn() {
        let got = json!({"items": {SIDE_KEY: {"value": [
            {"part": "avatar", "shown": false},
            {"part": "cwd", "shown": true},
            {"part": "recent"}
        ]}}});
        let (parts, _) = arrange(&["avatar", "cwd", "recent"], &read(&got, SIDE_KEY));
        assert_eq!(parts, [("cwd", 0), ("recent", 0)]);
    }
}
