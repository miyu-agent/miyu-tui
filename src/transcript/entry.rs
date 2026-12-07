//! 正文里的一条：种类、字、属于哪一轮，和各种条目自己带的东西。

use crate::core::{Level, Report, Sent};

use super::{Chip, Progress, Segment};

/// 正文里一条的种类，决定怎么画。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// 你说的话。
    User,
    /// 她的回答。
    Reply,
    /// 时间线的一段：思考、调工具。
    Steps,
    /// 打断了、撤销了这类旁白。
    Note,
    /// 出错了。
    Error,
    /// 一轮做完的收尾行：模型、用时、做完的时刻。
    Done,
    /// 核心断开时那一轮的收尾：和被打断的一个样子，整行红（蓝图「连核心」第 7 条）。
    Cut,
    /// 撤销了几轮：一行说明，点开看你说的那句的全文（`text`）。
    Undo,
    /// 一条后台任务结束的通知（`job` 里是记号和能点开看的全文）；抽屉了结以后的那一行（不允许、取消）也是它。
    Job,
    /// 提问答了：旧版的引用块，行首暗色竖线、整块暗色（蓝图「确认和提问的抽屉」第 6 条）。
    Answered,
    /// 一段回顾：和提问答了的引用块一个样子（蓝图「回顾」第 2 条）。
    Recap,
    /// 老会话按页读，更早的还有：正文最上面一行暗色的「正在读更早的…」（蓝图「会话列表」第 5 条「按页读」）。
    Older,
    /// 她发出去的一张图（核心 X-19）：和回答一样画在正文里（蓝图「她发的图」）。
    Media,
    /// 她给人看的一个文件（核心 D-5 `show`）：图画出来，别的一张卡片（蓝图「展示」）。
    Shown,
    /// 她说出来的一段语音（核心 SD-1）：一行语音条，点一下放、再点停（蓝图「她说的语音」）。
    Voice,
    /// 人打的 `/dream` 整理完的回执：暗色 `✦` 打头一行，点开列日志里真正存下的改、删、摘要（蓝图「整理记忆」第 6 条）。
    Dreamt,
}

/// 后台任务结束的通知：成败决定记号的颜色（蓝图「后台命令、子代理和侧边栏」第 5 条）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobMark {
    /// 做完了：绿 `●`。
    Done,
    /// 失败了：红 `✗`。
    Failed,
    /// 停掉了（连同抽屉取消）：暗 `●`，整行暗。
    Stopped,
    /// 监视的命令出了一批行（排期第 37 条）：强调色 `◆`，命令照旧在跑。
    Lines,
}

/// 通知里的记号，和点开看的全文（子代理的报告；没有的是空的）。
#[derive(Debug, Clone)]
pub struct JobNote {
    /// 记号。
    pub mark: JobMark,
    /// 点开看的全文。
    pub detail: String,
    /// 哪条任务的（任务编号）；演示的、不是任务的是 `None`。
    pub source: Option<String>,
}

/// 正文里的一条。
#[derive(Debug, Clone)]
pub struct Entry {
    /// 生出来时发的编号，这次启动里不重复：排好的行按它记（`ui/row_cache`），不按它在正文里排第几。
    pub id: u64,
    /// 种类。
    pub kind: Kind,
    /// 字；时间线那一条没有字。
    pub text: String,
    /// 时间线那一条的一段；别的是 `None`。
    pub segment: Option<Segment>,
    /// 属于哪一轮；你刚说、还没开轮的，和撤销说明这类不属于哪一轮的，是 `None`。
    pub turn: Option<u64>,
    /// 回顾讲到的最后一轮：撤销了那一轮跟着藏起来（`tui.md`「回顾」第 5 条）。别的条是 `None`。
    pub covers: Option<u64>,
    /// 这一轮被撤掉了：不画，恢复时再画。
    pub hidden: bool,
    /// 你说的话发出去时正在回答：先排着，列在运行状态行下面；开了它那一轮才进正文（`tui.md`「运行状态行和排队的消息」第 5 条）。
    pub queued: bool,
    /// 你说的话落盘以后的序号（`message.user`）：认它开了哪一轮、被退回的是哪一句。别的条是 `None`。
    pub seq: Option<u64>,
    /// 撤销那一行：核心回应里给人看的几样。别的条是 `None`。
    pub undo: Option<Report>,
    /// 人点开了：撤销那一行下面铺底色写全文。
    pub open: bool,
    /// 你说的话发出去那一刻的权限级别：竖线照它上色，之后换了级别也不变。别的条是 `None`。
    pub level: Option<Level>,
    /// 后台任务结束的通知：记号和全文。别的条是 `None`。
    pub job: Option<JobNote>,
    /// 别处来的话的来处（蓝图「别处来的话」第 2 条）：`从 B 收到消息` 这样一句；你在这个界面说的话是 `None`。
    pub from: Option<String>,
    /// 你说的话里的块：粘贴块点开看全文，附件不展开（蓝图「正文」第 2 条、「输入框」第 12 条）。别的条是空的。
    pub pasted: Vec<Chip>,
    /// 她的回答里点过的 `<details>`（第几个，从 0 数）：和它写的 `open` 反过来（蓝图「她的回答：Markdown」第 15 条）。
    pub details: Vec<usize>,
    /// 正在压缩的那一行的进度（蓝图「正文」第 9 条）。压好了、失败了是 `None`。
    pub progress: Option<Progress>,
    /// 旁白前面绿色的记号（压好了的 `● `，蓝图「正文」第 9 条）；别的是 `None`。
    pub mark: Option<String>,
    /// 她发出去的那张图。别的条是 `None`。
    pub media: Option<Sent>,
    /// 她给人看的那个文件（蓝图「展示」）。别的条是 `None`。
    pub shown: Option<crate::core::Shown>,
    /// 她说出来的那段语音（蓝图「她说的语音」）。别的条是 `None`。
    pub voice: Option<crate::core::Voice>,
    /// 用程序开不了：副本的完整路径，卡片最后一行写它（蓝图「展示」第 7 条）。别的是 `None`。
    pub unopened: Option<String>,
    /// 你说的话什么时候说的：看着发的是发的那一刻，补发来的是事件的时刻（`/jump` 的列表右边写它）。别的条是 `None`。
    pub at: Option<jiff::Timestamp>,
    /// 整理回执点开列的：日志里真正存下的改、删、摘要。别的条是空的。
    pub kept: Vec<crate::dream::Kept>,
    /// 你用 `!` 打的命令（蓝图「人自己跑命令 `!`」第 4 条）：`text` 是命令行，跑完了带结果。别的条是 `None`。
    pub shell: Option<Shell>,
    /// 回答了提问的那一块（`Kind::Answered`）：一道一问一答，`text` 只是头一行「你回答了 N 个问题」（`ui/answered_rows.rs`）。
    /// 别的条是空的。
    pub answers: Vec<crate::drawer::Exchange>,
}

/// 你用 `!` 打的一条命令。
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Shell {
    /// 跑完了的结果；还在跑、还排着的是 `None`。
    pub ran: Option<crate::core::ShellRan>,
    /// 跑着时读到的输出（`shell.output`，`app/shell_live.rs`）：还在跑时画最后几行。
    pub live: Option<crate::core::JobOutput>,
    /// 读输出的那一次还没回来。
    pub reading: bool,
    /// 不再读了（核心说没有这一份了、旧核心不认）：等 `shell.ran`。
    pub unreadable: bool,
}

impl Entry {
    /// 只有种类和字的一条，别的都空着。
    pub fn new(id: u64, kind: Kind, text: String) -> Entry {
        Entry {
            id,
            kind,
            text,
            segment: None,
            turn: None,
            covers: None,
            hidden: false,
            queued: false,
            seq: None,
            undo: None,
            open: false,
            level: None,
            job: None,
            from: None,
            pasted: Vec::new(),
            details: Vec::new(),
            progress: None,
            mark: None,
            media: None,
            shown: None,
            voice: None,
            unopened: None,
            at: None,
            kept: Vec::new(),
            shell: None,
            answers: Vec::new(),
        }
    }

    /// `/jump`、侧边栏「跳转消息」列的样子：跑命令的写成「! 命令行」（「人自己跑命令 `!`」第 5 条）。
    pub fn listed(&self) -> String {
        match self.shell {
            Some(_) => format!("! {}", self.text),
            None => self.text.clone(),
        }
    }

    /// 放回输入框、记进输入历史时的样子：跑命令的前面加 `!`（「人自己跑命令 `!`」第 5 条）。
    pub fn typed(&self) -> String {
        match self.shell {
            Some(_) => format!("!{}", self.text),
            None => self.text.clone(),
        }
    }
}
