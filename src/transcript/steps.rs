//! 时间线的一段：她开口说话之前的那一串步骤，思考、调工具（`13-终端界面.md` 第三节）。
//!
//! 一段在进行时展开，说话了、这一轮结束了就收成一行（「说话就收起」）；人点过的照人的意思。

use std::cell::{Cell, OnceCell};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde_json::Value;

use miyu_client::protocol::Said;
use miyu_client::texts::Subject;

use crate::config::{Timeline, ToolKind};
use crate::core::ToolStatus;

/// 时间线的一段。
#[derive(Debug, Clone)]
pub struct Segment {
    /// 一步步，照先后。
    pub steps: Vec<Step>,
    /// 这一段结束了：她开口说话了，或者这一轮结束了。
    pub finished: bool,
    /// 人点过：展开还是收起。没点过的照「进行中展开、结束收起」。
    pub open: Option<bool>,
}

impl Segment {
    /// 空的一段。
    pub fn new() -> Self {
        Self {
            steps: Vec::new(),
            finished: false,
            open: None,
        }
    }

    /// 现在是不是展开的：人点过的照人点的；没点过的，进行中展开，收好了照 `fold` 收不收（蓝图「时间线」第 18 条）。
    /// 里面有人点开的一步的不自己收（第 21 条子规则，2026-11-02 项目主人：「我正在看呢……应该由我来收缩」）。
    pub fn expanded(&self, fold: bool) -> bool {
        let reading = self.steps.iter().any(|s| s.open == Some(true));
        self.open.unwrap_or(!self.settled() || !fold || reading)
    }

    /// 收好了：这一段结束了，而且没有还在跑的步骤。插进一条回报时前面那段结束了，可里面的命令还在跑的，等它跑完再收
    /// （「时间线」第 21 条，2026-10-20 项目主人验收 shellhook 时报：后台命令来了，前台的时间线收起了，可里面的命令还在跑）。
    pub fn settled(&self) -> bool {
        self.finished && !self.steps.iter().any(Step::busy)
    }

    /// 在转圈的那一步（蓝图「时间线」第 19 条）：她还在写（思考中、准备……）的是最后那一步；都写完了，是最前面
    /// 那一个没结果的（核心不报哪一个开始跑了，排在前面的就是在跑的那个）。都有结果了是 `None`。
    pub fn active(&self) -> Option<usize> {
        let writing = self.steps.last().is_some_and(|s| match &s.kind {
            StepKind::Thought { .. } => s.busy(),
            StepKind::Tool { state, .. } => *state == ToolState::Preparing,
            StepKind::Report { .. } => false,
        });
        if writing {
            return Some(self.steps.len() - 1);
        }
        self.steps.iter().position(Step::busy)
    }

    /// 这一段结束了：还在准备、在跑的步骤，照原样留着（它们的结果还会来）；在想的停表。
    pub fn finish_at(&mut self, now: Instant) {
        self.finished = true;
        for step in &mut self.steps {
            if let StepKind::Thought { .. } = step.kind {
                step.stop_at(now);
            }
        }
    }
}

/// 一步。
#[derive(Debug, Clone)]
pub struct Step {
    /// 是什么。
    pub kind: StepKind,
    /// 什么时候开始的。
    pub started: Instant,
    /// 用了多久；还在进行的是 `None`。
    pub took: Option<Duration>,
    /// 人点过：铺开还是收起；没点过的照配置（`opened`）。
    pub open: Option<bool>,
    /// 调工具的调用编号，`message.assistant` 来了才知道；工具结果照它找回这一步。
    pub call_id: Option<String>,
    /// 结果里的图的内容哈希（读了图片文件的 `read`）：时间线把图接在这一步下面（「时间线」第 8 条）。
    pub images: Vec<String>,
    /// 调工具的那一步，调用那一刻的显示名（结果里的 `display_name`，核心 9-8 六补）：语言到名字，有的照它写，卸了包、关了
    /// 服务也不变（「时间线」第 3 条）；没有的是空的，照这一刻的工具表（`human.get`）。
    pub display: BTreeMap<String, String>,
    /// 这一步发出去了几张图（`tool.result` 的 `sent`，核心 X-19）：收起那一行照它认「只为发一张图」（「时间线」第 17 条）。
    pub sent: usize,
    /// 给人看的结构化结果（`tool.result` 的 `detail`）：点开照 `timeline.json` 的 `bodies` 画（「时间线」第 8 条）。
    pub detail: Option<Value>,
    /// 在跑时最新的一行进度（`tool.progress` 里 `miyu-progress: ` 开头的，见 `progress.rs`）：标题后面暗色接着写，
    /// 有了结果就去掉（「时间线」第 8a 条）。
    pub progress: Option<String>,
    /// 供应商侧工具（模型在供应商那边自己跑的，事件里的 `hosted_tool`）：谁跑的，供应商编号。核心执行的是 `None`。
    pub hosted: Option<String>,
    /// 照参数比出来加了几行、删了几行（[`Step::changed_lines`]）；还没数过的是空的。
    pub(super) changed_lines: OnceCell<Option<(usize, usize)>>,
    /// 思考的字认到哪、最后一个标题在哪（`thought.rs`）：字只往后长，每次只认新来的那一截。
    pub(super) titled: Cell<super::thought::Titled>,
}

/// 一步的种类。
#[derive(Debug, Clone)]
pub enum StepKind {
    /// 思考，带着想的字。
    Thought {
        /// 想的字。
        text: String,
    },
    /// 调一件工具。
    Tool {
        /// 工具名，例如 `shell`。
        name: String,
        /// 参数的 JSON，边收边接。
        args: String,
        /// 参数收齐以后读成的值；读不懂的是 `Null`。
        parsed: Value,
        /// 进行到哪了。
        state: ToolState,
        /// 结果里的字。
        output: String,
        /// 结果那一句（`human`），标题后面照它写。
        said: Option<Said>,
    },
    /// 一轮进行中来的回报（后台命令完成、子代理报完这类，发版前 check 21）：不再切断时间线，当成里面的一步。
    Report {
        /// 记号、点开看的全文、哪条任务的。
        note: super::JobNote,
        /// 那一行的字。
        text: String,
        /// 收起那一行照它数。
        class: ReportClass,
    },
}

/// 回报是哪一类：收起那一行各数各的（「N 个后台命令完成」）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportClass {
    /// 后台命令结束了（完成、失败、停掉）。
    Command,
    /// 后台任务（子代理）结束了。
    Task,
    /// 别的：监视的命令出了一批行、别的会话停了。
    Other,
}

/// 一件工具进行到哪了。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolState {
    /// 她还在写参数：时间线上是「准备……」那一行。
    Preparing,
    /// 参数写完了，等结果。
    Running,
    /// 有结果了，带着状态。
    Done(ToolStatus),
}

impl Step {
    /// 现在是不是铺开全文：人点过的照人点的；没点过的照配置，思考、命令、编辑各一个开关（蓝图「时间线」第 18 条）。
    pub fn opened(&self, timeline: &Timeline) -> bool {
        self.open.unwrap_or_else(|| {
            let expand = &timeline.expand;
            match &self.kind {
                StepKind::Thought { .. } => expand.thought,
                StepKind::Tool { name, .. } => match timeline.kinds.get(name) {
                    Some(ToolKind::Command) => expand.command,
                    Some(ToolKind::Edit) => expand.edit,
                    Some(
                        ToolKind::Agent
                        | ToolKind::Message
                        | ToolKind::Remember
                        | ToolKind::Search
                        | ToolKind::Fetch,
                    )
                    | None => false,
                },
                StepKind::Report { .. } => false,
            }
        })
    }

    /// 新的一步，从现在算起。
    pub fn new(kind: StepKind) -> Self {
        Self {
            kind,
            started: Instant::now(),
            took: None,
            open: None,
            call_id: None,
            images: Vec::new(),
            display: BTreeMap::new(),
            sent: 0,
            detail: None,
            progress: None,
            hosted: None,
            changed_lines: OnceCell::new(),
            titled: Cell::default(),
        }
    }

    /// 新的一步，从 `at` 算起（补发来的照事件的时刻，`clock.rs`）。
    pub fn starting(kind: StepKind, at: Instant) -> Self {
        Self {
            started: at,
            ..Self::new(kind)
        }
    }

    /// 照参数比出来加了几行、删了几行；参数不是编辑、写入那样的是 `None`（2026-11-28 审计第一批第 5 条）。只比一次、记在这
    /// 一步上：编辑、写入成了的，工具结果到的那一刻就记下（`results.rs`），侧边栏、「文件修改」那一页每帧照记下的数，不再每帧
    /// 把全会话的差异重比一遍（差异缓存只留 32 份，改过 32 步以后每帧全不命中）。参数收全了才不再变，有了结果以后才问它。
    pub fn changed_lines(&self) -> Option<(usize, usize)> {
        *self.changed_lines.get_or_init(|| match &self.kind {
            StepKind::Tool { parsed, .. } => {
                crate::diff::from_args(parsed).map(|d| (d.added, d.removed))
            }
            StepKind::Thought { .. } | StepKind::Report { .. } => None,
        })
    }

    /// 在 `now` 停表。停过的不再动。
    pub fn stop_at(&mut self, now: Instant) {
        self.took
            .get_or_insert_with(|| now.saturating_duration_since(self.started));
    }

    /// 还在进行：要转圈。
    pub fn busy(&self) -> bool {
        match &self.kind {
            StepKind::Thought { .. } => self.took.is_none(),
            StepKind::Tool { state, .. } => !matches!(state, ToolState::Done(_)),
            StepKind::Report { .. } => false,
        }
    }

    /// 出错了：图标换成叉，字变红。认 `error` 和 `denied`（被拒：只读时的写入、确认时不允许的；2026-09-30 项目主人：
    /// 写入被拒和写成了看起来一模一样）；打断、跳过不算坏。
    pub fn failed(&self) -> bool {
        matches!(
            &self.kind,
            StepKind::Tool {
                state: ToolState::Done(ToolStatus::Error | ToolStatus::Denied),
                ..
            }
        )
    }

    /// 用了多久：停了的照停表，还在进行的照到现在。
    pub fn elapsed(&self) -> Duration {
        self.took.unwrap_or_else(|| self.started.elapsed())
    }

    /// 这一步的工具算哪一类，和核心视图的 `summary` 同一套：核心执行的照 `kinds`；供应商侧工具照 `hosted` 表对上的核心工具
    /// 归类，表里没有的算别的工具（蓝图「时间线」第 17 条）。思考、回报是 `None`。
    pub fn tool_kind(&self, timeline: &Timeline) -> Option<ToolKind> {
        let StepKind::Tool { name, .. } = &self.kind else {
            return None;
        };
        let name = match &self.hosted {
            Some(_) => &timeline.hosted.get(name)?.core,
            None => name,
        };
        timeline.kinds.get(name).copied()
    }

    /// 参数里的一个字符串，没有的是 `None`。
    pub fn arg(&self, key: &str) -> Option<&str> {
        match &self.kind {
            StepKind::Tool { parsed, .. } => parsed[key].as_str(),
            StepKind::Thought { .. } | StepKind::Report { .. } => None,
        }
    }

    /// 工具说的对象（`subject`，核心 PK-H1 起可以写几个参数）在这一步的参数里第一个有值的。
    pub fn picked(&self, subject: &Subject) -> Option<&str> {
        match &self.kind {
            StepKind::Tool { parsed, .. } => subject.pick(parsed).map(|(_, value)| value),
            StepKind::Thought { .. } | StepKind::Report { .. } => None,
        }
    }
}

/// 收起时那一行要的数：几条命令、几处编辑、几件别的工具、几段思考、几个出错。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tally {
    /// 执行命令。
    pub commands: usize,
    /// 编辑、写文件。
    pub edits: usize,
    /// 别的工具。
    pub tools: usize,
    /// 派子代理。
    pub agents: usize,
    /// 给子代理（和父会话）留言。
    pub messages: usize,
    /// 给别的会话留言（`to` 是会话编号，核心 C-5）。
    pub session_messages: usize,
    /// 记住（`remember`）。
    pub remembered: usize,
    /// 网络搜索（`web_search`）。
    pub searched: usize,
    /// 抓取网页（`web_fetch`）。
    pub fetched: usize,
    /// 思考。
    pub thoughts: usize,
    /// 出错。
    pub errors: usize,
    /// 一轮里来的回报，照 [`ReportClass`] 的先后：后台命令、后台任务、别的（发版前 check 21）。
    pub reports: [usize; 3],
    /// 思考加起来用了多久。
    pub thinking: Duration,
    /// 这一段从第一步开始到最后一步结束的实际时长（收起那一行末尾写它，`tui.md`「时间线」第 17 条）。
    pub span: Duration,
    /// 这一段做事的只有一件（命令、编辑、别的工具、子代理、留言合起来算一件）。
    pub lone: bool,
    /// 一段里只有一条命令、它有短标题时，那条命令的短标题：收起那一行打头用它；和编辑、别的工具同段也用
    /// （蓝图「时间线」第 17 条，2026-10-02 项目主人定）。
    pub command_title: Option<String>,
}

impl Tally {
    /// 数一段：一步工具算哪一类照 [`Step::tool_kind`]，没有的算工具。
    pub fn count(segment: &Segment, timeline: &Timeline) -> Self {
        let mut tally = Tally::default();
        for step in &segment.steps {
            if step.failed() {
                tally.errors += 1;
            }
            match &step.kind {
                StepKind::Thought { .. } => {
                    tally.thoughts += 1;
                    tally.thinking += step.elapsed();
                }
                StepKind::Tool { .. } => match step.tool_kind(timeline) {
                    Some(ToolKind::Command) => tally.commands += 1,
                    // 出错、被拒的编辑没改成：算成用过一件工具、一个出错，不算编辑（「时间线」收起那一行）。
                    Some(ToolKind::Edit) if step.failed() => tally.tools += 1,
                    Some(ToolKind::Edit) => tally.edits += 1,
                    Some(ToolKind::Agent) => tally.agents += 1,
                    Some(ToolKind::Message)
                        if step
                            .arg("to")
                            .is_some_and(crate::session_list::looks_like_session) =>
                    {
                        tally.session_messages += 1;
                    }
                    Some(ToolKind::Message) => tally.messages += 1,
                    // 出错、被拒的没记成：算工具（同编辑；和核心视图的 group summary 同一个算法，9-8 十补）。
                    Some(ToolKind::Remember) if step.failed() => tally.tools += 1,
                    Some(ToolKind::Remember) => tally.remembered += 1,
                    // 网络搜索、抓取网页（2026-10-19 项目主人：原来算进 Used 2 tools）；出错的照旧算工具。
                    Some(ToolKind::Search | ToolKind::Fetch) if step.failed() => tally.tools += 1,
                    Some(ToolKind::Search) => tally.searched += 1,
                    Some(ToolKind::Fetch) => tally.fetched += 1,
                    None => tally.tools += 1,
                },
                StepKind::Report { class, .. } => tally.reports[*class as usize] += 1,
            }
        }
        let first = segment.steps.iter().map(|s| s.started).min();
        let end = segment.steps.iter().map(|s| s.started + s.elapsed()).max();
        if let (Some(first), Some(end)) = (first, end) {
            tally.span = end.saturating_duration_since(first);
        }
        // 思考不算做事：先想一下再跑一条命令，照样写这条命令的短标题（项目主人选的 A）。
        let doers = tally.commands
            + tally.edits
            + tally.tools
            + tally.agents
            + tally.messages
            + tally.session_messages
            + tally.remembered
            + tally.searched
            + tally.fetched;
        tally.lone = doers == 1;
        // 一段里只有一条命令、它有短标题就写它：和编辑、别的工具同段也写（2026-10-02 项目主人定）。
        // 同段别的工具也可能带 `description`（派子代理），要认准命令那一步。
        if tally.commands == 1 {
            tally.command_title = segment
                .steps
                .iter()
                .filter(|step| step.tool_kind(timeline) == Some(ToolKind::Command))
                .find_map(|step| step.arg("description").filter(|s| !s.trim().is_empty()))
                .map(str::to_string);
        }
        tally
    }
}
