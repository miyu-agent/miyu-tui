//! 连接（蓝图 `app.md` 的 `link` 块）：连着核心的一头，和核心给的资料：能做什么、工具给人看的名字、金额排最前的
//! 币种、默认的聊天模型、启动时认出的界面语言。

use crate::core::Core;
use crate::human::Human;

/// 连接。
pub struct Link {
    /// 连着核心的一头。
    pub core: Core,
    /// 上回告诉核心开着的会话（`viewing.rs`）：变了才再说；连上、重连以后是 `None`，再说一遍。
    pub viewing: Option<Option<String>>,
    /// 有人认领了后台通知（核心 TR-1 `notices.claim`，托盘）：没人开着的会话、给人的通知不弹，开着的照常（`notices.rs`）。
    pub notices_claimed: bool,
    /// 每个模型、池收哪几种附件（`attachments.rs`，照 `model.list`）。
    pub abilities: crate::core::Abilities,
    /// 工具给人看的显示名（仓库 `resources/software/basesystem/human/`）。
    pub human: Human,
    /// 金额排最前的币种（`usage.currency`，连上时读）。
    pub currency: String,
    /// 默认的聊天模型（`uses.chat`）：还没开会话的照它认收哪几种附件。
    pub default_chat: Option<String>,
    /// 要过给人看的字了：连上头一次读到头的配置时要（排在读配置、人格列表后面，「连核心」第 9 条）。
    pub human_asked: bool,
    /// 读到的、画首页要用的几样，退出时记下、下次起来先照它画（`look.rs`）。
    pub look: super::look::Look,
    /// 读配置攒着合成一条问的（`config_asks.rs`）。
    pub config_asks: super::config_asks::ConfigAsks,
    /// 启动时照系统认出来的界面语言：`/language` 选回自动用它，框的第一行写它（蓝图「界面语言」）。
    pub system_language: crate::language::Language,
    /// 扩展包放的界面块（蓝图「界面块」，`app/widgets.rs`）。
    pub widgets: crate::widgets::Widgets,
    /// 开机启动核心：在后台跑 `miyu service`（配置页「开机启动」，`crate::service`）。
    pub service: crate::service::Service,
    /// 「软件后台」打开后台页：在后台跑 `miyu pkg page`（配置页第 43c 条，`crate::backstage`）。
    pub backstage: crate::backstage::Backstage,
    /// 「文件修改」那一页打开文件、在文件夹里选中它：在后台做（`app/files_open.rs`）。
    pub opener: crate::launch::opener::Opener,
    /// 问了这个会话换算好的金额（`bill_refresh.rs`）：问的是哪个会话。
    pub bill_asked: Option<String>,
    /// 语音：总线上的 `stt`、`tts`，麦克风、朗读在哪一步（`app/voice.rs`，设计 20）。
    pub voice: crate::voice::Voice,
    /// 唤醒表里跑在已有会话上的循环（`schedules` 流，蓝图「循环」）：输入框上面、侧边栏照看着的会话挑。
    pub loops: Vec<crate::core::Loop>,
    /// 打了 `/loop` 以后新出现的循环：它交的第一次由核心的回执说（`loops.rs`）。
    pub loops_sent: super::loops::Sent,
}
