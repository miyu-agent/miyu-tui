//! 后台任务的几种事件和别处来的话（蓝图 `tui.md`「后台命令、子代理和侧边栏」「别处来的话」，`kernel/events-bodies.md`）：
//! 工具结果 `effects` 里的 `job.started`、`job.messaged`，`job.reported`、`child.reported`，不是这个界面发的
//! `message.user`。

use serde_json::Value;

use super::Push;

/// 一句不是这个界面发的话（`message.user`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    /// 它的序号。
    pub seq: u64,
    /// 谁发的。
    pub from: Sender,
    /// 说的字（文字那几块连起来）。
    pub text: String,
    /// 附的图片、文件（核心 C-9：别的会话发来的话也能带附件），照先后。
    pub attached: Vec<super::Attached>,
    /// 场所里的人戳了 AI 一下（`venue.poke`，核心 VP-1补）：那人设的后缀（`venue.poke_text`，不可信），没写的是空的。没戳的是
    /// `None`。
    pub poke: Option<String>,
}

/// 谁发的（`by`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sender {
    /// 人：同一个人在别的地方说的，带着那个头报的种类（`by.head`，核心 VN-1：`tui`、`web`、`cli`、`shellhook`）；没写的是
    /// `None`。
    Person(Option<String>),
    /// 通讯平台上的人（`external`，核心 VW-2；对应表认出是主人、带 `via` 的也算）：只有看场所会话时才见得到。
    External(Speaker),
    /// 别的 harness 报的名字（`miyu ask --from`，施工 7-10）。名字不可信。
    Harness(String),
    /// 另一个会话：子代理给主会话的留言，或者子会话里看到的主会话的交代、留言（施工 7-7）。
    Session(String),
    /// 别的（新版本才有的）。
    Other,
}

/// 通讯平台上说话的人（`by` 是 `external`）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Speaker {
    /// 平台身份（`by.id`，例如 `qq:20001`）。
    pub id: Option<String>,
    /// 那条消息写的名字（`venue.name`，群名片、昵称）：只当显示名，不可信。
    pub name: Option<String>,
    /// 桥报的是管理员（`by.role` 是 `manager`）。
    pub manager: bool,
}

/// 派出去一个后台任务（`job.started`）。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct JobStart {
    /// 哪一步派的：照它的参数写命令本身、交代的活。
    pub call_id: String,
    /// 任务编号（`j2`、`j2.1`）。
    pub job: String,
    /// 是子代理（`what` 是 `agent`）；别的当后台命令。
    pub agent: bool,
    /// 调用时写的 `description`。
    pub title: String,
    /// 子代理的会话。
    pub session: Option<String>,
    /// 前台跑的子代理（核心 T-1 下：预设关了「后台运行」时）：派它的那一步等它报回来，结果到的时候它已经做完了。不是后台
    /// 任务：不进任务条、侧边栏（蓝图「后台命令、子代理和侧边栏」）。
    pub foreground: bool,
    /// fork 出来的子代理（核心 A-F 补，`fork: true`）：子代理状态行名字前面画分叉图标（2026-10-26 项目主人）。
    pub fork: bool,
}

/// 为什么结束。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum JobReason {
    /// 命令自己退出了（被信号杀掉的也算）；子代理那一轮做完了（`done`）。
    Finished,
    /// 被停掉了。
    Stopped,
    /// 撤销派它的那一轮时停掉的。
    Undone,
    /// 核心重启、崩了停掉的（`restarted`、`aborted`）。
    Restarted,
    /// 跑到最长时间停掉的（核心 7-12 下，`jobs.max_running`）。
    TimedOut,
    /// 输出超过上限停掉的（核心 7-12 下，5 GB）。
    TooLarge,
    /// 监视的命令一小时里出了 120 批，被核心停下（核心 MN-1，排期第 37 条）。
    TooChatty,
}

impl JobReason {
    fn parse(text: &str) -> Self {
        match text {
            "stopped" => Self::Stopped,
            "undone" => Self::Undone,
            "restarted" | "aborted" => Self::Restarted,
            "timed_out" => Self::TimedOut,
            "too_large" => Self::TooLarge,
            "too_chatty" => Self::TooChatty,
            _ => Self::Finished,
        }
    }
}

/// 一个后台任务结束了（`job.reported`、`child.reported`）。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct JobEnd {
    /// 任务编号。
    pub job: String,
    /// 为什么结束。
    pub reason: JobReason,
    /// 命令的退出码。
    pub exit_code: Option<i32>,
    /// 杀掉命令的信号。
    pub signal: Option<u32>,
    /// 跑了多久（毫秒）。
    pub duration_ms: Option<u64>,
    /// 子代理交回来的回答；命令没有。
    pub text: String,
}

/// 工具结果里的 `effects`：派出去的、留了言的。
pub(super) fn effects(body: &Value, out: &mut Vec<Push>) {
    let call_id = body["call_id"].as_str().unwrap_or_default();
    let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
    for effect in body["effects"].as_array().into_iter().flatten() {
        match effect["kind"].as_str() {
            Some("job.started") => out.push(Push::JobStarted(JobStart {
                call_id: call_id.to_string(),
                job: text(&effect["job"]),
                // 任务的种类照协议是 `agent`、`command`：10-01 改名 `subagent` 的是工具，不是这一格（review，2026-10-11）。
                agent: effect["what"] == "agent",
                title: text(&effect["title"]),
                session: effect["session"].as_str().map(str::to_string),
                foreground: effect["foreground"] == true,
                fork: effect["fork"] == true,
            })),
            Some("job.messaged") => out.push(Push::JobMessaged(text(&effect["job"]))),
            _ => {}
        }
    }
}

impl JobStart {
    /// 列着的一个（订阅回应、`view.page` 回应里的 `jobs`，核心 9-6）：写法同 `job.started`，不知道是哪一步派的。
    pub fn listed(item: &Value) -> JobStart {
        let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
        JobStart {
            call_id: String::new(),
            job: text(&item["job"]),
            agent: item["what"] == "agent",
            title: text(&item["title"]),
            session: item["session"].as_str().map(str::to_string),
            foreground: item["foreground"] == true,
            fork: item["fork"] == true,
        }
    }

    /// 一格 `jobs` 里列着的全部；没有这一格的是 `None`。
    pub fn list(jobs: &Value) -> Option<Vec<JobStart>> {
        Some(jobs.as_array()?.iter().map(JobStart::listed).collect())
    }
}

/// 监视的后台命令出了一批行（`job.lines`，核心 MN-1，排期第 37 条）：不是任务了结，命令照旧在跑。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobLines {
    /// 任务编号。
    pub job: String,
    /// 这一批全文（最多 4000 个字，截过的中间有一行写省了多少）。
    pub text: String,
    /// 几行。
    pub lines: u64,
}

/// `job.lines`。
pub(super) fn lines(body: &Value) -> Push {
    Push::JobLines(JobLines {
        job: body["job"].as_str().unwrap_or_default().to_string(),
        text: body["text"].as_str().unwrap_or_default().to_string(),
        lines: body["lines"].as_u64().unwrap_or_default(),
    })
}

/// `job.reported`、`child.reported`。
pub(super) fn reported(body: &Value) -> Push {
    let int = |k: &str| body[k].as_i64();
    Push::JobEnded(JobEnd {
        job: body["job"].as_str().unwrap_or_default().to_string(),
        reason: JobReason::parse(body["reason"].as_str().unwrap_or_default()),
        exit_code: int("exit_code").and_then(|c| i32::try_from(c).ok()),
        signal: int("signal").and_then(|c| u32::try_from(c).ok()),
        duration_ms: body["duration_ms"].as_u64(),
        text: body["text"].as_str().unwrap_or_default().to_string(),
    })
}

/// 这个界面发的那一句（界面早画上了、只配序号的）里有只给了路径的附件：传的时候核心说太大才改的（核心 AT-1），界面这时才
/// 知道是哪几块，交回这一句附的全部，照先后对上。别的（别处来的、补发的）在 [`said`] 里已经带着附件，不另交。
pub(super) fn sent_as_path(event: &Value, mine: &dyn Fn(&str) -> bool) -> Option<Push> {
    let seq = event["seq"].as_u64()?;
    let own = event["by"]["kind"] == "person" && event["cause"].as_str().is_some_and(mine);
    if !own || super::typed_text(&event["body"]).is_some() {
        return None;
    }
    let attached = super::read_attached(&event["body"]);
    attached
        .iter()
        .any(|a| a.path_only)
        .then_some(Push::PathOnly { seq, attached })
}

/// `message.user`：这个界面发的交回序号，到点交进来的交回那一句，别处来的交回谁发的、说了什么。`mine` 照 `cause` 认。
pub(super) fn said(event: &Value, mine: &dyn Fn(&str) -> bool) -> Option<Push> {
    let seq = event["seq"].as_u64()?;
    if let Some(round) = super::wake::wake(event, seq) {
        return Some(round);
    }
    let by = &event["by"];
    // 命令模板展开成的（核心 X-14 上）：给人看的是人敲的那一行（`body.command.text`），不是展开给模型的那段。
    let typed = super::typed_text(&event["body"]);
    if by["kind"] == "person" && event["cause"].as_str().is_some_and(mine) {
        // 自己发的话界面早画上了，只配序号；自己打的命令模板界面没画过（交给核心的是命令），照那一行画上。
        return Some(match typed {
            Some(text) => Push::Said {
                seq,
                text,
                attached: super::read_attached(&event["body"]),
            },
            None => Push::UserMessage(seq),
        });
    }
    let text = || {
        let text: Vec<&str> = event["body"]["blocks"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|b| b["text"].as_str())
            .collect();
        text.join("\n")
    };
    // 到点的定时任务、循环交进来的（核心 J-1 上）：照你说的话画（2026-10-27 项目主人：「不用有什么特别的显示，正常和用户
    // 消息类似发出去就行」）。模块发的、带着人敲的那一行（旧日志里人敲 `/goal <目标>` 当场开的第一轮，核心 FX-15）也一样：
    // 你发的是什么，显示的就是什么（2026-11-22 项目主人）。
    if by["kind"] == "schedule" || (by["kind"] == "module" && typed.is_some()) {
        return Some(Push::Said {
            seq,
            text: typed.unwrap_or_else(text),
            attached: super::read_attached(&event["body"]),
        });
    }
    // 旧日志里长期目标自己开的一轮：收成一行，英文续轮提示不露（`Push::Continued`）。
    if by["kind"] == "module" && by["id"] == "goal" {
        return Some(Push::Continued { seq });
    }
    let words = |v: &Value| {
        v.as_str()
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(str::to_string)
    };
    let venue = &event["body"]["venue"];
    let from = match by["kind"].as_str() {
        // 主人在平台上说的（对应表认出来的，带 `via`）：在场所会话里和别人一样写「昵称（qq:号）」。
        Some("person") if by.get("via").is_some() => Sender::External(Speaker {
            id: words(&by["via"]),
            name: words(&venue["name"]),
            manager: false,
        }),
        Some("person") => Sender::Person(words(&by["head"])),
        Some("external") => Sender::External(Speaker {
            id: words(&by["id"]),
            name: words(&venue["name"]),
            manager: by["role"] == "manager",
        }),
        Some("harness") => Sender::Harness(by["name"].as_str().unwrap_or_default().to_string()),
        Some("session") => Sender::Session(by["id"].as_str().unwrap_or_default().to_string()),
        _ => Sender::Other,
    };
    Some(Push::Foreign(Said {
        seq,
        from,
        text: typed.unwrap_or_else(text),
        attached: super::read_attached(&event["body"]),
        poke: (venue["poke"] == true).then(|| words(&venue["poke_text"]).unwrap_or_default()),
    }))
}
