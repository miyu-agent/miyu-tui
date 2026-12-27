//! 几块界面的字：回顾、改名、后台任务和别处来的话、换模型和冷却（`text/<语言>.json` 里各一格）。

/// 回顾的字（蓝图「回顾」）。
#[derive(Debug, Clone)]
#[cfg_attr(test, derive(serde::Deserialize, PartialEq))]
#[cfg_attr(test, serde(deny_unknown_fields))]
pub struct RecapTexts {
    /// 正文里那一段，`{text}` 是核心给的那一句。
    pub label: String,
    /// 发出去时弹的提示。
    pub working: String,
}

crate::from_json::record! { RecapTexts, deny { label, working } }

/// 改名的字（蓝图「改名」）。
#[derive(Debug, Clone)]
#[cfg_attr(test, derive(serde::Deserialize, PartialEq))]
#[cfg_attr(test, serde(deny_unknown_fields))]
pub struct RenameTexts {
    /// 改成了，`{title}` 是新标题。
    pub done: String,
    /// 让模型重起标题的请求发出去了。
    pub retitling: String,
    /// 重起标题没起成（核心 TT-3 的 `session.retitle_failed`）：核心那一句换不出字时用。
    pub failed: String,
    /// 去掉了标题（`/rename -`）。
    pub removed: String,
    /// 太长不发，`{max}` 是上限。
    pub too_long: String,
}

crate::from_json::record! { RenameTexts, deny { done, retitling, failed, removed, too_long } }

/// `/compact-line` 的字（核心 CT-1，蓝图「会话的压缩触发线」）：`{n}` 是百分之几；`_bare` 是读不到配置的值时用的。
#[derive(Debug, Clone)]
#[cfg_attr(test, derive(serde::Deserialize, PartialEq))]
#[cfg_attr(test, serde(deny_unknown_fields))]
pub struct CompactLineTexts {
    pub set_to: String,
    pub off: String,
    pub off_bare: String,
    pub pinned: String,
    pub system: String,
    pub system_bare: String,
    /// 不在 20 到 95 里（核心 `bad_params`，`data.field` 是 `compaction_line`；不是数的当场说）。
    pub range: String,
    /// 还没开会话。
    pub not_open: String,
}

crate::from_json::record! {
    CompactLineTexts, deny {
        set_to, off, off_bare, pinned, system, system_bare, range, not_open,
    }
}

/// 后台命令、子代理的字（蓝图「后台命令、子代理和侧边栏」）。
#[derive(Debug, Clone)]
#[cfg_attr(test, derive(serde::Deserialize, PartialEq))]
#[cfg_attr(test, serde(deny_unknown_fields))]
pub struct JobTexts {
    /// 框下面那一行的后台按钮，`{count}` 在跑的命令数。
    pub button: String,
    /// 后台面板的标题。
    pub title: String,
    /// 面板标题下面那行，`{count}` 在跑的命令数。
    pub active: String,
    /// 面板最下面的按键提示。
    pub hint: String,
    /// 命令后面的状态：运行中 `{elapsed}`、完成 `{elapsed}`、失败 `{code}`、已停止。
    pub running: String,
    /// 见 `running`。
    pub done: String,
    /// 见 `running`。
    pub failed: String,
    /// 见 `running`。
    pub stopped: String,
    /// 正文里的通知：后台命令完成 `{title}` `{elapsed}`。
    pub done_note: String,
    /// 后台命令失败 `{title}` `{code}`。
    pub failed_note: String,
    /// 后台命令停了 `{title}`。
    pub stopped_note: String,
    /// 后台任务（子代理）完成 `{title}` `{elapsed}`。
    pub agent_note: String,
    /// 没起名字的子代理写成什么：`{n}` 是派它的会话第几个派出去的子代理（`jobs/name.rs`，照网页 `notes.agent_nth`）。
    pub agent_nth: String,
    /// 通知前面成功的记号（绿）。
    pub ok_mark: String,
    /// 通知前面失败的记号（红）。
    pub fail_mark: String,
    /// 通知前面停了的记号（暗）。
    pub stop_mark: String,
    /// 子代理状态行第一行：主会话。
    pub main: String,
    /// 收起来的，`{count}` 个（子代理状态行：只有露着的下面藏着的）。
    pub more: String,
    /// 子代理状态行露着的跟着焦点滚了、只有上面藏着的，`{count}` 个（2026-12-07）。
    pub more_above: String,
    /// 子代理状态行上面、下面都藏着的，`{above}` `{below}` 个（2026-12-07）。
    pub more_both: String,
    /// 命令被信号杀掉的状态：`{signal}`。
    pub killed: String,
    /// 撤销时停掉的状态。
    pub undone: String,
    /// 核心重启时停掉的状态。
    pub restarted: String,
    /// 跑到最长时间停掉的（核心 7-12 下）。
    pub timed_out: String,
    /// 输出太大停掉的（核心 7-12 下）。
    pub too_large: String,
    /// 监视的命令出得太勤停掉的（核心 MN-1）。
    pub too_chatty: String,
    /// 监视的命令出了一批行，正文那一行：`{title}`、`{lines}`（排期第 37 条）。
    pub lines_note: String,
    /// 那一行的记号。
    pub lines_mark: String,
    /// 展开一条命令、点开结束的那一行：它一个字都没输出。
    pub no_output: String,
    /// 后台面板里结束了的多于一个时收起来的那一行：`{count}` 收了几条。
    pub more_ended: String,
    /// 展开以后最后那一行：收起。
    pub less_ended: String,
    /// 命令被信号杀掉的通知：`{title}` `{signal}`。
    pub killed_note: String,
    /// 子代理被停掉的通知：`{title}`，后面接 `{why}`。
    pub agent_stopped_note: String,
    /// 通知后面接的为什么停：撤销时停的。
    pub why_undone: String,
    /// 通知后面接的为什么停：核心重启时停的。
    pub why_restarted: String,
    /// 结束那一行后面写为什么停的：超时。
    pub why_timed_out: String,
    /// 输出太大。
    pub why_too_large: String,
    /// 监视的命令出得太勤。
    pub why_too_chatty: String,
    /// 子代理在想。
    pub doing_thinking: String,
    /// 子代理在说。
    pub doing_replying: String,
    /// 别处来的话那一行写的来处（蓝图「别处来的话」第 2 条）：同一个人在别处（网页、命令行）说的。
    pub from_person: String,
    /// 来处：同一个人在别的头上说的、认得出是哪种头（`by.head`，核心 VN-1），`{head}` 照 `heads` 换。认不得的照 `from_person`。
    pub from_person_at: String,
    /// 头的种类给人看的名字：`tui`、`web`、`cli`、`shellhook`。
    pub heads: std::collections::BTreeMap<String, String>,
    /// 来处：通讯平台上的人（`external`，核心 VW-2），名字、号都没有的。
    pub external: String,
    /// 来处：通讯平台上的人，`{name}` 是那条消息写的名字（不可信），`{id}` 是平台身份；没名字的只写号。
    pub external_speaker: String,
    /// 桥报的是管理员的（`role: manager`）：`{who}` 后面接。
    pub external_manager: String,
    /// 场所里的人戳了 AI 一下（核心 VP-1补）：一行暗字，`{who}` 同来处、不带管理员，`{suffix}` 是那人设的后缀（不可信）。
    pub poke: String,
    /// 来处：主会话（在子会话里看，交代的活、留言）。
    pub from_main: String,
    /// 来处：别的主会话（核心 C-5），`{id}` 短编号、`{title}` 标题。
    pub from_session: String,
    /// 同上，没有标题的。
    pub from_session_untitled: String,
    /// 「空了告诉我」那一行里的会话：`{id}` 短编号、`{title}` 标题（核心 C-6）。
    pub peer_who: String,
    /// 同上，没有标题的。
    pub peer_who_untitled: String,
    /// 那个会话干完活空下来了，写成它回复了，`{who}`。
    pub peer_idle: String,
    /// 等了 12 小时作废了，`{who}`。
    pub peer_expired: String,
    /// 那个会话没了，`{who}`。
    pub peer_gone: String,
    /// 认不得的原因，`{who}`、`{reason}`。
    pub peer_other: String,
    /// 来处：这个会话派的子代理，`{title}` 它的名字（`jobs/name.rs`）。
    pub from_agent: String,
    /// 同上，没起名字的：`{n}` 同 `agent_nth`。
    pub from_agent_nth: String,
    /// 来处：别的 harness，`{name}` 它报的名字（洗过）。
    pub from_harness: String,
    /// 收着时那一行：`{from}` 来处，`{text}` 话的预览。
    pub received: String,
    /// 切进子会话时输入框上边框右边写的：`{title}` 子代理的名字。
    pub child_tag: String,
    /// 子代理报完了、还在看它时，状态行里写的「完成」（用时写在右边，不重复）。
    pub finished: String,
}

crate::from_json::record! {
    JobTexts, deny {
        button, title, active, hint, running, done, failed, stopped, done_note, failed_note,
        stopped_note, agent_note, agent_nth, ok_mark, fail_mark, stop_mark, main, more, more_above, more_both, killed, undone,
        restarted, timed_out, too_large, too_chatty, lines_note, lines_mark, no_output, more_ended,
        less_ended, killed_note, agent_stopped_note, why_undone, why_restarted, why_timed_out,
        why_too_large, why_too_chatty, doing_thinking, doing_replying, from_person, from_person_at,
        heads, external, external_speaker, external_manager, poke, from_main, from_session,
        from_session_untitled, peer_who, peer_who_untitled, peer_idle, peer_expired, peer_gone,
        peer_other, from_agent, from_agent_nth, from_harness, received, child_tag, finished,
    }
}

/// 换模型、冷却的字（蓝图「配置与模型」第 2、7 条，核心 8-9）。
#[derive(Debug, Clone)]
#[cfg_attr(test, derive(serde::Deserialize, PartialEq))]
#[cfg_attr(test, serde(deny_unknown_fields))]
pub struct ModelTexts {
    /// 出错换到别的端点，`{from}` → `{to}`（端点/模型）。
    pub failover: String,
    /// 都在冷却，还不知道几时恢复。
    pub cooling: String,
    /// 都在冷却，`{n}` 分钟后恢复。
    pub cooling_until: String,
    /// 钉着的模型没了、退回默认，`{from}` → `{to}`（引用）。
    pub replaced: String,
}

crate::from_json::record! { ModelTexts, deny { failover, cooling, cooling_until, replaced } }

/// 撤销点开以后，改回的每个文件后面写的：照结局（`protocol/undo.md` 的 `outcome`）。
#[derive(Debug, Clone)]
#[cfg_attr(test, derive(serde::Deserialize, PartialEq))]
#[cfg_attr(test, serde(deny_unknown_fields))]
pub struct UndoFileTexts {
    /// 改回了。
    pub restored: String,
    /// 之后又被改过。
    pub changed: String,
    /// 已经不在了。
    pub missing: String,
    /// 原处被占了。
    pub occupied: String,
    /// 回收站里已经没有了。
    pub gone: String,
    /// 改之前的内容没存下来。
    pub unsaved: String,
    /// 回收站收不了。
    pub unavailable: String,
    /// 出错了（后面接系统的原话）。
    pub failed: String,
    /// 认不出的结局。
    pub other: String,
    /// 差异没交全，`{count}` 行。
    pub more: String,
}

crate::from_json::record! {
    UndoFileTexts, deny {
        restored, changed, missing, occupied, gone, unsaved, unavailable, failed, other, more,
    }
}

impl UndoFileTexts {
    /// 这个结局写什么。
    pub fn outcome(&self, outcome: &str) -> &str {
        match outcome {
            "restored" => &self.restored,
            "changed" => &self.changed,
            "missing" => &self.missing,
            "occupied" => &self.occupied,
            "gone" => &self.gone,
            "unsaved" => &self.unsaved,
            "unavailable" => &self.unavailable,
            "failed" => &self.failed,
            _ => &self.other,
        }
    }
}

/// 人用 `!` 跑命令的字（蓝图「人自己跑命令 `!`」，排期第 21 条）。
#[derive(Debug, Clone)]
#[cfg_attr(test, derive(serde::Deserialize, PartialEq))]
#[cfg_attr(test, serde(deny_unknown_fields))]
pub struct ShellTexts {
    /// 框空着时写的。
    pub placeholder: String,
    /// 框里有附件时回车弹的。
    pub no_attachments: String,
    /// 跑着。
    pub running: String,
    /// 跑完了：`{code}` 退出码、`{elapsed}` 用时。
    pub exited: String,
    /// 被信号杀掉：`{signal}`、`{elapsed}`。
    pub signal: String,
    /// 跑到时限被杀（2026-12-06 起核心不再限时，旧会话里的照样认）。
    pub timed_out: String,
    /// 你打断的。
    pub interrupted: String,
    /// 核心重启、崩了，没跑完。
    pub aborted: String,
    /// 运行状态行：最近那条 `!` 命令还在跑时写的词（不从词库挑：这几秒模型没在想，2026-12-07 真机实测）。
    pub pulse: String,
}

crate::from_json::record! {
    ShellTexts, deny {
        placeholder, no_attachments, running, exited, signal, timed_out, interrupted, aborted, pulse,
    }
}

/// 前缀要变时问人的框（蓝图「前缀要变」，排期第 59 条）。
#[derive(Debug, Clone)]
#[cfg_attr(test, derive(serde::Deserialize, PartialEq))]
#[cfg_attr(test, serde(deny_unknown_fields))]
pub struct PrefixTexts {
    /// 框的标题。
    pub title: String,
    /// 文件列表上面那一行。
    pub files: String,
    /// 没列出来的：`{n}`。
    pub more: String,
    /// 三个按钮：直接发送、压缩上下文并发送、取消。
    pub buttons: [String; 3],
}

crate::from_json::record! { PrefixTexts, deny { title, files, more, buttons } }

/// 停止核心并退出时问人的框（蓝图「停止核心并退出」）。
#[derive(Debug, Clone)]
#[cfg_attr(test, derive(serde::Deserialize, PartialEq))]
#[cfg_attr(test, serde(deny_unknown_fields))]
pub struct ShutdownTexts {
    /// 框的标题。
    pub title: String,
    /// 会一起停下的，一样一行。
    pub notes: Vec<String>,
    /// 两个按钮：停止并退出、取消。
    pub buttons: [String; 2],
    /// 停着的时候左下角写的，带着不想等了怎么走。
    pub working: String,
    /// 核心拒了：`{reason}`。
    pub failed: String,
}

crate::from_json::record! { ShutdownTexts, deny { title, notes, buttons, working, failed } }

/// 她发出去的图画不成时（终端显示不了图、读不成）那一行打头的，后面跟 `alt`（蓝图「她发的图」）。
#[derive(Debug, Clone)]
#[cfg_attr(test, derive(serde::Deserialize, PartialEq))]
#[cfg_attr(test, serde(deny_unknown_fields))]
pub struct SentTexts {
    /// 表情包：`[表情包]`。
    pub sticker: String,
    /// 别的图：`[图片]`。
    pub image: String,
}

crate::from_json::record! { SentTexts, deny { sticker, image } }
