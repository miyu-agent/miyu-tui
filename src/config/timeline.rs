//! 时间线的样子（`resources/timeline.json`、`text/<语言>.json` 的 `summary`，蓝图「时间线」）：工具的分类、转圈、预览几行、
//! 收起那一行的说法、哪几样默认铺开。

use std::collections::HashMap;

use serde_json::Value;

/// 时间线收起那一行的几种说法。两个的是 `[一个的写法, 几个的写法]`，`{count}` 是几个。
#[derive(Debug, Clone)]
#[cfg_attr(test, derive(serde::Deserialize, PartialEq))]
pub struct Summary {
    /// 跑过命令：打头的那一格。
    pub ran: [String; 2],
    /// 没跑命令、用过别的工具：打头的那一格。
    pub used: [String; 2],
    /// 只编辑过：打头的那一格。
    pub made: [String; 2],
    /// 编辑。
    pub edits: [String; 2],
    /// 别的工具。
    pub tools: [String; 2],
    /// 思考。
    pub thoughts: [String; 2],
    /// 出错。
    pub errors: [String; 2],
    /// 派过子代理：打头的那一格。
    pub spawned: [String; 2],
    /// 给子代理留过言：打头的那一格。
    pub messaged: [String; 2],
    /// 给别的会话留过言：打头、不打头都写这一格（核心 C-5）。
    pub messaged_sessions: [String; 2],
    /// 派子代理（不打头时）。
    pub agents: [String; 2],
    /// 留言（不打头时）。
    pub messages: [String; 2],
    /// 记住过（`remember`）：打头的那一格（2026-10-17 项目主人：记住单算一类，搜记忆不用）。
    pub remembered: [String; 2],
    /// 记住（不打头时）。
    pub memories: [String; 2],
    /// 打头的「Searched the web 1 time」「… {count} times」。
    pub searched: [String; 2],
    /// 不打头的「1 search」「{count} searches」。
    pub searches: [String; 2],
    /// 打头的「Fetched 1 page」「Fetched {count} pages」。
    pub fetched: [String; 2],
    /// 不打头的「1 page」「{count} pages」。
    pub pages: [String; 2],
    /// 只想过：`{elapsed}` 是想了多久。
    /// 一轮里来的回报，照 `ReportClass` 的先后：后台命令完成、后台任务完成、回报（发版前 check 21）。
    pub reports: [[String; 2]; 3],
    pub thought_for: String,
}

crate::from_json::record! {
    Summary {
        ran, used, made, edits, tools, thoughts, errors, spawned, messaged, messaged_sessions,
        agents, messages, remembered, memories, searched, searches, fetched, pages, reports,
        thought_for,
    }
}

/// 时间线的样子：工具的分类、转圈、预览几行。头自己定的（`13-终端界面.md` 第三节的表：图标、连接行归终端界面）。
#[derive(Debug, Clone)]
#[cfg_attr(test, derive(serde::Deserialize, PartialEq))]
pub struct Timeline {
    /// 哪几件工具算哪一类（`command`、`edit`），没写的算工具。图标在 `resources/icons/`（蓝图「图标」）。
    pub kinds: HashMap<String, ToolKind>,
    /// 供应商侧工具（模型在供应商那边自己跑的，事件里的 `hosted_tool`）对上的核心工具：照核心 `resources/core/view.json`
    /// 的 `hosted` 抄的，标题照对上的那件写显示名、对象；对不上的写原名、没有对象（核心 `view.md`「供应商侧工具」）。
    #[cfg_attr(test, serde(default))]
    pub hosted: HashMap<String, Hosted>,
    /// 对象是本机路径的几件工具：标题里的路径文件真在的，点了用系统的打开方式开（蓝图「时间线」第 7a 条）。
    pub path_tools: Vec<String>,
    /// 参数里会话编号叫什么：带着它的一步，对象后面跟「会话 短编号」（蓝图「时间线」第 8 条，核心 C-4 的 `history`）。
    pub session_arg: String,
    /// 转圈的一帧帧。
    pub spinner: Vec<String>,
    /// 转圈一帧多少毫秒。
    pub spinner_ms: u64,
    /// 命令的预览最多几行。
    pub preview_rows: usize,
    /// 思考滚着显示最后几行。
    pub thought_rows: usize,
    /// 思考那一行后面接的那一小段（窥视）最多几个字，一行放不下的再截（蓝图「时间线」第 5 条，同网页的 `peek_chars`）。
    pub peek_chars: usize,
    /// 步与步之间的连接线，预览行首的竖线也是它。
    pub line: String,
    /// 排着队、还没开始的步，转圈那一格写的（`tui.md`「时间线」第 19 条）。
    pub queued: String,
    /// 限制工具时间线滚动区域：进行中的那一段最多露一步完整思考、完整命令的高度，收起时不放开视口
    /// （蓝图「时间线」第 20 条）。关掉是全部展开、收起时放开一次视口。
    pub limit_live: bool,
    /// 预览放不下时那一行打头的符号。
    pub omitted: String,
    /// 一段做完要不要收成一行（蓝图「时间线」第 18 条）。
    pub fold: bool,
    /// 哪几样默认铺开全文。
    pub expand: Expand,
    /// 点开一步画什么，没写的画结果的原文（蓝图「时间线」第 8 条；2026-10-17 项目主人：记忆、知识库的结果是给模型看的
    /// 英文，点开要画给人看的）。
    #[cfg_attr(test, serde(default))]
    pub bodies: HashMap<String, Body>,
}

crate::from_json::record! {
    Timeline {
        kinds, hosted(default), path_tools, session_arg, spinner, spinner_ms, preview_rows,
        thought_rows, peek_chars, line, queued, limit_live, omitted, fold, expand, bodies(default),
    }
}

/// 一件供应商侧工具对上的核心工具（`timeline.json` 的 `hosted`）。
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(test, derive(serde::Deserialize))]
pub struct Hosted {
    /// 核心那件工具的名字，例如 `web_search`。
    #[cfg_attr(test, serde(rename = "as"))]
    pub core: String,
    /// 对象看供应商那件工具的哪个参数；拿不准的不写。
    #[cfg_attr(test, serde(default))]
    pub subject: Option<String>,
}

crate::from_json::record! { Hosted { core("as"), subject(default) } }

/// 点开一步画的东西（`timeline.json` 的 `bodies`）。
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(test, derive(serde::Deserialize))]
#[cfg_attr(test, serde(rename_all = "snake_case"))]
pub enum Body {
    /// 点不开：标题那一句就够了。
    None,
    /// 这个参数的字。
    Arg(String),
    /// 这两个参数（改前、改后）排出来的差异。
    Diff([String; 2]),
    /// `detail` 的记忆、对话片段（`memory_search`）；没有 `detail` 的照结果的原文。
    Memories,
    /// `detail` 的知识库命中（`kb_search`）。
    Hits,
    /// `detail` 的一页文档，照 Markdown 画（`kb_read`）。
    Page,
    /// 留言（`send_message`）：发给谁（会话的标题、子代理的名字）、完整的消息、附件。
    Message,
    /// 问顾问（`advisor`，核心 ADV-2，设计 69）：问的话（`question`），空一行，顾问的回答照 Markdown 画。
    Advice,
}

crate::from_json::choice! {
    Body {
        None = "none",
        Arg(String) = "arg",
        Diff([String; 2]) = "diff",
        Memories = "memories",
        Hits = "hits",
        Page = "page",
        Message = "message",
        Advice = "advice",
    }
}

impl Timeline {
    /// 终端自己的配置项里管时间线的那几个键（终端软件包清单 `[settings.timeline_*]`，「时间线」第 18 条）。
    pub const KEYS: [&'static str; 7] = [
        "tui.timeline_fold",
        "tui.timeline_expand_thought",
        "tui.timeline_expand_command",
        "tui.timeline_expand_edit",
        "tui.timeline_limit_live",
        "tui.timeline_thought_rows",
        "tui.timeline_preview_rows",
    ];

    /// 思考、命令预览的行数能配到多少（终端软件包清单里写的 `min`、`max` 同这里）。
    const ROWS: std::ops::RangeInclusive<u64> = 3..=60;

    /// 照 `config.get` 读来的这几项改：写了的盖过 `timeline.json`，没有的（旧核心没这几项）照原样。
    pub fn apply(&mut self, got: &Value) {
        let value = |key: &str| &got["items"][key]["value"];
        let [
            fold,
            thought,
            command,
            edit,
            limit,
            thought_rows,
            preview_rows,
        ] = Self::KEYS;
        let pick = |slot: &mut bool, key: &str| {
            if let Some(value) = value(key).as_bool() {
                *slot = value;
            }
        };
        pick(&mut self.fold, fold);
        pick(&mut self.expand.thought, thought);
        pick(&mut self.expand.command, command);
        pick(&mut self.expand.edit, edit);
        pick(&mut self.limit_live, limit);
        // 思考滚着显示几行、命令预览几行（发版前 check，2026-11-12 项目主人）：进行中那一段最多露几行照它们算
        // （`ui/timeline/mod.rs` 的 `live_cap`）。超出范围的拉回范围里。
        let rows = |slot: &mut usize, key: &str| {
            if let Some(n) = value(key).as_u64() {
                let n = n.clamp(*Self::ROWS.start(), *Self::ROWS.end());
                *slot = usize::try_from(n).unwrap_or(*slot);
            }
        };
        rows(&mut self.thought_rows, thought_rows);
        rows(&mut self.preview_rows, preview_rows);
    }

    /// 转圈转到第 `frame` 帧画哪个记号。帧是空表时交回空串、不越界：读主题时空表已经换成默认主题的帧
    /// （`themed::timeline`），这里再兜一层（2026-11-28 审计第三批 MT-32）。
    pub fn spin(&self, frame: usize) -> &str {
        self.spinner
            .get(frame % self.spinner.len().max(1))
            .map_or("", String::as_str)
    }

    /// 能配的那几样现在是什么：排版缓存的指纹带它，改了就重排。
    pub fn shape(&self) -> ([bool; 5], [usize; 2]) {
        (
            [
                self.fold,
                self.expand.thought,
                self.expand.command,
                self.expand.edit,
                self.limit_live,
            ],
            [self.thought_rows, self.preview_rows],
        )
    }
}

/// 一件工具在时间线上算哪一类：数收起那一行、画预览和差异照它。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(test, derive(serde::Deserialize))]
#[cfg_attr(test, serde(rename_all = "snake_case"))]
pub enum ToolKind {
    /// 执行命令：标题写短标题，下面预览命令。
    Command,
    /// 编辑、写入：标题写加减的行数，点开是差异。
    Edit,
    /// 派子代理：标题写任务编号和描述，点开是交代的活（`prompt`）（2026-09-30 项目主人：原来写结果那一句，点开是它）。
    Agent,
    /// 给子代理留言：画法和别的工具一样，收起那一行单算一类（`Messaged 1 agent`）。
    Message,
    /// 记住（`remember`）：收起那一行单算一类（`Remembered 1 memory`，2026-10-17 项目主人）。
    Remember,
    /// 网络搜索（`web_search`）：收起那一行单算一类（`Searched the web 1 time`，2026-10-19 项目主人）。
    Search,
    /// 抓取网页（`web_fetch`）：收起那一行单算一类（`Fetched 1 page`，同一天）。
    Fetch,
}

crate::from_json::choice! {
    ToolKind {
        Command = "command",
        Edit = "edit",
        Agent = "agent",
        Message = "message",
        Remember = "remember",
        Search = "search",
        Fetch = "fetch",
    }
}

/// 时间线里哪几样默认铺开全文（`timeline.json` 的 `expand`，蓝图「时间线」第 18 条）。
#[derive(Debug, Clone)]
#[cfg_attr(test, derive(serde::Deserialize, PartialEq))]
#[cfg_attr(test, serde(deny_unknown_fields))]
pub struct Expand {
    /// 思考。
    pub thought: bool,
    /// 执行命令。
    pub command: bool,
    /// 编辑、写入的差异。
    pub edit: bool,
}

crate::from_json::record! { Expand, deny { thought, command, edit } }

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::config::Config;

    #[test]
    fn the_terminals_settings_override_the_shipped_timeline() {
        // 「时间线」第 18 条（2026-10-10）：配置页改的 `tui.timeline_*` 盖过 `timeline.json`，没写的照出厂。
        let mut timeline = Config::builtin().unwrap().timeline;
        let shipped = timeline.shape();
        timeline.apply(&json!({"items": {}}));
        assert_eq!(timeline.shape(), shipped, "没写的照出厂");
        timeline.apply(&json!({"items": {
            "tui.timeline_fold": {"value": false},
            "tui.timeline_expand_thought": {"value": true},
            "tui.timeline_expand_command": {"value": true},
            "tui.timeline_expand_edit": {"value": true},
            "tui.timeline_limit_live": {"value": false}
        }}));
        assert!(!timeline.fold && !timeline.limit_live);
        assert!(timeline.expand.thought && timeline.expand.command && timeline.expand.edit);
    }

    #[test]
    fn the_thought_and_preview_rows_can_be_set_within_a_range() {
        // 发版前 check（2026-11-12 项目主人）：思考滚着显示几行、命令预览几行能配，出厂 15、10。
        let mut timeline = Config::builtin().unwrap().timeline;
        assert_eq!((timeline.thought_rows, timeline.preview_rows), (15, 10));
        timeline.apply(&json!({"items": {
            "tui.timeline_thought_rows": {"value": 8},
            "tui.timeline_preview_rows": {"value": 30}
        }}));
        assert_eq!((timeline.thought_rows, timeline.preview_rows), (8, 30));
        timeline.apply(&json!({"items": {
            "tui.timeline_thought_rows": {"value": 1},
            "tui.timeline_preview_rows": {"value": 999}
        }}));
        assert_eq!(
            (timeline.thought_rows, timeline.preview_rows),
            (3, 60),
            "超出范围的拉回来"
        );
    }

    #[test]
    fn every_timeline_key_is_declared_in_the_package_manifest() {
        // 配置页照核心按清单给的项画（「时间线」一组按 `tui.timeline_` 前缀分，`settings/pages/schema.rs`）：清单里没写的画不出来。
        let manifest = include_str!("../../tui/package.toml");
        for key in super::Timeline::KEYS {
            let name = key.trim_start_matches("tui.");
            assert!(
                manifest.contains(&format!("[settings.{name}]")),
                "{key} 没写进 tui/package.toml"
            );
        }
        let shipped = Config::builtin().unwrap().timeline;
        for (name, rows) in [
            ("timeline_thought_rows", shipped.thought_rows),
            ("timeline_preview_rows", shipped.preview_rows),
        ] {
            let at = manifest.find(&format!("[settings.{name}]")).unwrap();
            let section = &manifest[at..];
            let section = &section[..section[1..].find("\n[").map_or(section.len(), |n| n + 1)];
            assert!(
                section.contains(&format!("default = {rows}")),
                "{name} 的出厂值同 timeline.json"
            );
            assert!(section.contains("min = 3") && section.contains("max = 60"));
        }
    }
}
