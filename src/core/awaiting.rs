//! 等着回应、回应要另外办的请求：`serve.rs` 照请求编号记着，`asides.rs` 发不对着会话的请求时写上。

/// 等着回应、回应要另外办的请求（记着请求的编号）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Awaiting {
    /// 撤销：回应里给人看的几样交给界面。
    Revert,
    /// 退回排队的话：成了照推送办，拒了（已经听到了、没有排着的）弹核心的原话。
    Withdraw,
    /// 恢复：同上。
    Unrevert,
    /// 说一句话：成了不用管，拒了要撤掉先画上的那句。
    Send,
    /// 重做：同上。
    Redo,
    /// 订阅另一个会话：回应里的限额交给界面，说明是哪个会话。
    Watch(String),
    /// 读一条后台命令的输出：哪个会话、任务编号、是不是接着读的一段。
    Output(String, String, bool),
    /// 读一条 `!` 命令的输出：哪个会话、那句话的序号、是不是接着读的一段。
    ShellOutput(String, u64, bool),
    /// 要回顾：交回的是上一句的，界面照回应画（写成了的照推送画）。
    Recap,
    /// 改名：成了弹一句（`None` 是去掉了标题）。
    Rename(Option<String>),
    /// 让模型重起标题：请求发出去了弹一句，标题照推送换；没东西可起的另说。
    Retitle,
    /// 带 `after` 订阅：回应到了算补完（「会话列表」第 5 条）。
    Replay(String),
    /// 重连以后带 `after` 重订主会话（review B7，2026-10-11）：回应照补完办，只是不算接上一个老会话（工作区不另写一句）。
    Rejoin(String),
    /// 要最新一页（核心 9-6 下）：到了画进去，再带 `after` 订阅；核心旧的照旧补整份。
    Page(String),
    /// 要更早的一页：到了交给界面拼在前面。
    Older(String),
    /// 列出会话：回应交给界面。
    List,
    /// 订阅会话列表（核心 9-5）：回应的整张列表交给界面；老核心不认的不说。
    SessionsStream,
    /// 订阅软件包列表（只听工具目录变了，`packages.rs`）：回应不用；老核心不认的不说。
    PackagesStream,
    /// 订阅给人的通知（核心 J-3 中，`notices.rs`）：回应不用；老核心不认的不说。
    NoticesStream,
    /// 订阅唤醒表（核心 J-1 下，`schedules.rs`）：回应的整张交给界面画循环；老核心不认的不说。
    SchedulesStream,
    /// 订阅总线（核心 BUS-2，`bus.rs`）：回应的整份名字交给界面；老核心不认的不说。
    BusStream,
    /// 读界面语言：回应交给界面。
    UiLanguage,
    /// 要给人看的字：回应交给界面。
    Human,
    /// 要模型资料：冷却着的最早恢复交给界面。
    Models,
    /// 要 `/model` 框里的一行行。
    Choices,
    /// 要 `/effort` 框里的几级。
    Efforts,
    /// 要一个网址的卡片。
    LinkPreview(String),
    /// 一段段读一个 blob：哪个、读回来的。
    Blob(String, Vec<u8>),
    /// 画一张 mermaid 图：哪份源码。
    Mermaid(String),
    /// `@` 文件列表问的：哪个词。
    Files(crate::mention::Word),
    /// 换模型：成了交给界面（引用）。
    Configure(String),
    /// 换这个会话的思考强度（核心 SM-1）：成了交给界面（哪一级）。
    EffortSet(Option<String>),
    /// 配置页的一条请求：界面给的编号。
    Ask(u64),
    /// 列人格：回应交给界面。
    Personas,
    /// 列预设：回应交给界面。
    Presets,
    /// 列软件包：回应交给界面。
    Packages,
    /// 查用量（`/usage`）：哪一样。
    Usage(super::UsageKind),
    /// 斜杠命令（`command.run`）：回执交给界面。
    CommandRun,
    /// 核心清单里的一条斜杠命令（[`super::Command::Slash`]）：办了照 `CommandRun`，被拒另报。
    Slash,
    /// 要核心认的斜杠命令。
    Catalog,
    /// 订阅界面块：回应交给界面。
    Widgets,
    /// 订阅记忆流（`/dream`）：回应、拒绝都不用看。
    Dream,
    /// 整理时取记忆的正文：哪个会话。
    DreamTexts(String),
    /// 叫停整理：回应、拒绝都不用看（整理那条 `/dream` 自己回「整理已中断」）。
    DreamStop,
    /// 调界面块的程序登记的方法：拒了的告诉界面。
    PackageCall,
    /// 写默认配置（`/model`、`/effort`、`/preset`、`/persona` 的 `Enter`）：成了不用说；拒了的弹「已切换，但默认没有保存：原因」。
    SetDefault,
    /// 回答确认、提问：问的会话、调用编号（拒了要告诉界面）。
    Answer(String, String),
}

/// 重起标题（`session.retitle`）被拒时界面认的原因码：核心的 `bad_params` 在这里只有一种意思——她一句带正文的回答都还没有，
/// 没东西可起（请求是头自己拼的，`session` 不会漏写），换成头自己的 `nothing_to_retitle` 好说一句人话；别的照原样。
pub(super) fn retitle_reason(reason: Option<String>) -> Option<String> {
    match reason.as_deref() {
        Some("bad_params") => Some("nothing_to_retitle".to_string()),
        _ => reason,
    }
}

#[cfg(test)]
mod tests {
    use super::retitle_reason;

    #[test]
    fn a_refused_retitle_with_bad_params_means_nothing_to_title() {
        assert_eq!(
            retitle_reason(Some("bad_params".into())).as_deref(),
            Some("nothing_to_retitle")
        );
        assert_eq!(
            retitle_reason(Some("session_not_found".into())).as_deref(),
            Some("session_not_found"),
            "别的原因照原样"
        );
        assert_eq!(retitle_reason(None), None);
    }
}
