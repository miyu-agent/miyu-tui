//! 界面上的字、布局的数值、模型的窗口：住在 `resources/` 的 JSON 里，编译时带进来。
//!
//! 仓库的规矩是「无硬编码」（`AGENTS.md`「代码的规矩」）。界面上的字照仓库
//! `resources/core/human/` 的做法，一种语言一份（蓝图「界面语言」：`languages.json` 那张表里有几种就有几份）。

use std::collections::HashMap;

use crate::commands::Commands;
use crate::core::Level;
use crate::language::{Language, LanguageTable};
use crate::markdown::{Languages, Math};
use crate::mascot::Look;
use crate::pulse::Words;
use crate::theme::Palette;
use localize::localized;

mod attach;
mod dream;
mod feature_tree;
mod figures;
mod files;
mod icons;
mod layout;
mod localize;
mod loops;
mod mention;
mod motion;
mod notes;
mod notify;
mod open;
mod panels;
pub mod slots;
mod themed;
mod timeline;
mod unread;
mod widgets;
mod words;
mod words_read;

pub use attach::{AttachLook, AttachTexts};
pub use dream::{DreamLook, DreamTexts};
pub use feature_tree::FeatureTreeTexts;
pub use figures::{FigureLook, Room};
pub use files::FilesTexts;
pub use icons::{ASCII as ASCII_ICONS, Icons};
pub use layout::{Bar, Dots, Layout, Shimmer};
pub use loops::LoopTexts;
pub use mention::{MentionLook, MentionTexts, SkillWordTexts};
pub use motion::CompactionMotion;
pub use notes::CompactionTexts;
pub use notify::{NotifyLook, NotifyTexts};
pub use open::OpenTexts;
pub use panels::{HistoryTexts, MenuTexts, UsageCellTexts};
pub use timeline::{Body, Hosted, Summary, Timeline, ToolKind};
pub use unread::UnreadTexts;
pub use widgets::{WidgetLayout, WidgetMarks};
pub use words::{
    CompactLineTexts, JobTexts, ModelTexts, PrefixTexts, RecapTexts, RenameTexts, SentTexts,
    ShellTexts, UndoFileTexts,
};

/// 界面上给人看的字。`{count}` 这样的占位由代码填。
#[derive(Debug, Clone)]
#[cfg_attr(test, derive(serde::Deserialize, PartialEq))]
pub struct Texts {
    /// 输入框空着时轮换的提示（蓝图「输入框」第 9 条）。
    pub tips: Vec<String>,
    /// 回答里 Markdown 要写的几个字（蓝图「她的回答：Markdown」第 12、15 条）。
    pub markdown: crate::markdown::Labels,
    /// 侧边栏：会话还没起名字时写的（蓝图「后台命令、子代理和侧边栏」第 7 条）。
    pub untitled: String,
    /// 侧边栏「跳转消息」那一段的小标题（排期第 15 条）。
    pub side_jumps: String,
    /// 挂载位的配置里有不认识的部件（「挂载位」第 2 条），`{names}` 是那几个名字。
    pub slot_unknown: String,
    /// 指针停在排队的话上时后面写的（「运行状态行和排队的消息」）。
    pub queued_withdraw: String,
    /// 旧日志里长期目标自己开一轮的那一行，连记号（蓝图「长期目标」）。
    pub continued: String,
    /// 侧边栏的短编号，`{id}` 是完整编号的前 8 位。
    pub side_id: String,
    /// 侧边栏「工作目录」那一段的标题。
    pub side_cwd: String,
    /// 侧边栏「最近会话」那一段的标题（「后台命令、子代理和侧边栏」第 7 条）。
    pub side_recent: String,
    /// 侧边栏「上下文」那一段的标题。
    pub side_context: String,
    /// 上下文用了多少，`{used}` `{window}` `{percent}`。
    pub side_context_value: String,
    /// 侧边栏「用量」那一段的标题。
    pub side_usage: String,
    /// 一共多少，`{tokens}`。
    pub side_total: String,
    /// 输入、输出各多少，`{input}` `{output}`。
    pub side_split: String,
    /// 缓存命中率，`{percent}`。
    pub side_hit: String,
    /// 压缩过几次，`{n}`；没压过不写。
    pub side_compactions: String,
    /// 意外断过几次缓存，`{n}`；没断过不写。
    pub side_breaks: String,
    /// 花了多少，`{amounts}`（`$0.42 + ¥1.30`，核心 8-15）；一笔都算不出的不写。
    pub side_cost: String,
    /// 后台命令、子代理的字。
    pub jobs: JobTexts,
    /// 人用 `!` 跑命令的字。
    pub shell: ShellTexts,
    /// 前缀要变时问人的框（蓝图「前缀要变」）。
    pub prefix: PrefixTexts,
    /// 帮助框里的字（`/help`）。
    pub help: crate::ui::help::Texts,
    /// 界面块上的字（蓝图「界面块」）。
    pub widget: crate::ui::widget::Texts,
    /// 用量框里的字（`/usage`）。
    pub usage: crate::ui::usage::Texts,
    /// `/status` 会话状态框的字。
    pub status: crate::ui::status_box::Texts,
    /// `/tool-list` 工具框的字。
    pub tool_list: crate::ui::tool_list::Texts,
    /// `/context` 上下文框的字。
    pub context_box: crate::ui::context_box::Texts,
    /// 配置页的字（`/config`，蓝图「配置页」）。
    pub settings: crate::settings::Texts,
    /// 确认和提问的抽屉上的字。
    pub drawer: crate::drawer::Texts,
    /// 输入框里粘贴块上写的，`{lines}` 行数。
    pub paste_label: String,
    /// 附件、文件块上写的（蓝图「输入框」第 12 条）。
    pub attach: AttachTexts,
    /// `@` 文件列表上写的。
    pub mention: MentionTexts,
    /// `$` 点名技能的列表上写的（发版前 check 26）。
    pub skill_word: SkillWordTexts,
    /// `Ctrl+V` 读不到剪贴板时的提示。
    pub clipboard_unreadable: String,
    /// 抽屉、历史搜索里 `Ctrl+V` 读不成字（多半剪贴板里是图片）：这里只收字。
    pub clipboard_text_only: String,
    /// `Ctrl+V` 剪贴板说有图，换着读法也读不出来、解不开（2026-12-06 主人：shell 里贴图不能把图的字节插进命令行）。
    pub clipboard_image_failed: String,
    /// 确认的抽屉里光标不在「不允许」上时贴图（核心 Q-A：只有拒绝能带图）。
    pub attach_deny_only: String,
    /// 回答里贴的图传不上，回答照样交了，`{message}` 是核心的原话。
    pub answer_files_lost: String,
    /// `Ctrl+V` 读到空剪贴板时的提示。
    pub clipboard_empty: String,
    /// 空会话的首页上，输入框空着时固定写的提示（蓝图「输入框」第 9 条）。
    pub home_placeholder: String,
    /// 打开的是导进来的只读存档：输入框空着时写的那一行（排期第 38 条，核心设计 58 第三节第 3 条）。
    pub archived_placeholder: String,
    /// 权限级别的叫法：`workspace`、`full`、`read_only`（`kernel/events-bodies.md` 的 `permission`）。
    pub levels: HashMap<Level, String>,
    /// 一轮做完的收尾行：`{time}` 做完的时刻，`{endpoint}` 端点，`{model}` 模型名，`{elapsed}` 用时（和「已思考」一个写法）。
    pub done: String,
    /// 输出的速度，`{rate}` 每秒几个 token。
    pub speed: String,
    /// 复制成功，`{count}` 是字数。
    pub copied: String,
    /// 复制失败，`{reason}` 是原因。
    pub copy_failed: String,
    /// `/copy` 还没有能复制的回答（蓝图「斜杠命令」`/copy`）。
    pub nothing_to_copy: String,
    /// 还在连核心。
    pub connecting: String,
    /// 连核心过了 3 秒还没好，接着等（核心 CS-6，口径同核心 `core/start/slow`）。
    pub core_starting: String,
    /// 核心没在跑，也没说怎么拉起来。
    pub no_core_bin: String,
    /// 连不上核心，`{reason}` 是原因。
    pub core_failed: String,
    /// 核心断开了，正在重新连接（蓝图「连核心」第 7 条）。
    pub reconnecting: String,
    /// 核心断开时在进行的那一轮收尾那一行。
    pub turn_cut: String,
    /// `MIYU_CORE_BIN` 指的程序不存在，`{path}` 是路径（第 8 条）。
    pub missing_core: String,
    /// 连不上核心时按 `Enter`：发不出去，字留在输入框里。
    pub not_connected: String,
    /// 核心是人停的（核心 CS-5）：「核心已停止」下面那一行，键名、做什么（「连核心」第 9 条）。
    pub start_core: [String; 2],
    /// 切会话还没换上来时按 `Enter`、打断、对着会话的命令：这一下不做（review B1）。
    pub switching: String,
    /// 崩了以后终端里说调用栈记在哪，`{path}` 是文件（蓝图「崩了」）。
    pub crash_saved: String,
    /// 系统通知上的字（蓝图「系统通知」第 3 条）。
    pub notify: NotifyTexts,
    /// 一条请求被拒，`{reason}` 是核心说的原因。
    pub refused: String,
    /// 这一轮被打断了。
    pub interrupted: String,
    /// 这一轮出错了，`{reason}` 是原因（`transcript/failure.rs` 拼的）。
    pub failed: String,
    /// 原因里人话和原话连起来：`{head}` 人话，`{message}` 原话。
    pub reason_with: String,
    /// 这几种 HTTP 状态码，原话前面加的人话（蓝图「正文」第 4 条）。
    pub status_hints: HashMap<String, String>,
    /// 知道还要等多久的：带 `{wait}` 的那几句、时间怎么写（`transcript/failure.rs`）。
    pub retry_after: crate::transcript::RetryAfter,
    /// 正在重试。
    pub retry: String,
    /// 老会话按页读，正文最上面那一行：更早的还有，正在读（蓝图「会话列表」第 5 条「按页读」）。
    pub older: String,
    /// 更早的一页读不成，弹的提示：`{reason}` 是核心的原话。
    pub older_failed: String,
    /// 空着按 `Ctrl+C` 的提示。
    pub exit_hint: String,
    /// `Ctrl+C` 清空了输入框的提示：清掉的按 `↑` 找回。
    pub input_cleared: String,
    /// 这句话放不进协议的一行（1 MiB），没发、留在输入框（`{size}` 是多大，「输入框」第 11 条，施工 YC-11）。
    pub too_long: String,
    /// 太长的话转成文字附件发出去了（`{name}` 附件的名字，施工 YC-11）。
    pub too_long_attached: String,
    /// 编辑上一句时输入框上边框写的（「输入框」第 13 条）。
    pub editing: String,
    /// 开不了链接、文件时的提示。
    pub open: OpenTexts,
    /// 在回答时按第一下 `Esc` 的提示。
    pub esc_hint: String,
    /// 要停子代理时按第一下 `Esc` 的提示（`app/stop_agents.rs`）。
    pub esc_agents_hint: String,
    /// 回答进行中按 `Ctrl+L` 的提示。
    pub no_clear_running: String,
    /// 暂存着东西时，输入框第一行最右边的标记。
    pub stashed: String,
    /// 收尾行后面的本轮用量，`{tokens}` 输入加输出，`{percent}` 命中率。
    pub done_usage: String,
    /// 请求被拒时，认得的原因码（`data.reason`）写的短话：只弹提示框，不写进正文，认不得的才照核心的原话写（蓝图「正文」第 6、9 条）。
    pub refusal_hints: HashMap<String, String>,
    /// 回顾（`/recap`，蓝图「回顾」）。
    pub recap: RecapTexts,
    /// 换模型、冷却的字（「配置与模型」第 2、7 条）。
    pub models: ModelTexts,
    /// 改名的提示。
    pub rename: RenameTexts,
    /// `/compact-line` 的提示。
    pub compact_line: CompactLineTexts,
    /// 「文件修改」的字（侧边栏那一块、那一页，check 9）。
    pub files: FilesTexts,
    /// 循环的字（蓝图「循环」）。
    pub loops: LoopTexts,
    /// 功能树的字（蓝图「配置页」第 38 条「功能树」）。
    pub feature_tree: FeatureTreeTexts,
    /// 输入历史列表上的字（蓝图「输入历史列表」）。
    pub history: HistoryTexts,
    /// 框下面那一行用量那一格的字。
    pub usage_cell: UsageCellTexts,
    /// `/jump` 的列表上的字，和输入历史列表一样的几格（蓝图「跳到说过的话」）。
    pub jump: HistoryTexts,
    /// 斜杠命令列表上的字（蓝图「斜杠命令列表」）。
    pub menu: MenuTexts,
    /// 压缩那几行（蓝图「正文」第 9 条）。
    pub compaction: CompactionTexts,
    /// 人打的 `/dream` 整理时那一块（蓝图「整理记忆」）。
    pub dream: DreamTexts,
    /// 会话读不了：日志中间坏了只能看、一时读不了过一会儿再试（`app/unread.rs`）。
    pub unread: UnreadTexts,
    /// 出错的分类写成人话：内核自己查出来的、没有原话的用（蓝图「正文」第 4 条）；认不得的照原样。
    pub error_classes: HashMap<String, String>,
    /// 图还在做时那一行占位。
    pub figure_pending: String,
    /// 她发出去的图画不成时那一行打头的（蓝图「她发的图」）。
    pub sent: SentTexts,
    /// 她给人看的文件：卡片、缩成的一行、打不开（蓝图「展示」）。
    pub shown: crate::ui::shown_rows::ShownTexts,
    /// 吉祥物包读不成、查不过，换回内置的（蓝图「吉祥物包」第 3 条）。
    pub mascot_failed: String,
    /// 主题包读不成，照默认主题画（蓝图「主题」第 3 条）。
    pub look_failed: String,
    /// 在 Linux 控制台里、界面是中文或日文时提示一次：控制台显示不了这些字（todolist 63）。
    pub console_cjk: String,
    /// 换了图标，`{name}` 是那一套的名字。
    pub icons_changed: String,
    /// 撤销那一行打头的：`已撤销`（不写几轮：撤销只能一轮一轮撤）。
    pub undone: String,
    /// 撤销那一行接着写的：`/restore 恢复`。
    pub undo_restore: String,
    /// 撤掉的几轮里有压缩时，撤销那一行下面那一句（施工 6-9）。
    pub undo_compactions: String,
    /// 撤掉的几轮里有清空：撤销那一行下面说一句（`/clear`，照 `miyu undo`）。
    pub undo_clears: String,
    /// 改回了几个文件，`{count}`。
    pub restored: String,
    /// 撤销点开以后，改回的每个文件后面写的（2026-10-02 项目主人要文件清单）。
    pub undo_files: UndoFileTexts,
    /// 撤销点开以后：停掉了几个后台任务，`{count}`（施工 7-8）。
    pub stopped_jobs: String,
    /// `/language` 换了语言以后提示的一句（蓝图「界面语言」）。
    pub language_switched: String,
    /// `/language` 开的框里的字。
    pub languages: crate::ui::languages::Texts,
    /// `/export` 开的框里的字（`ui/export_box.rs`）。
    pub export: crate::ui::export_box::Texts,
    /// 语音：出错的话、没听清、自动朗读（`voice.rs`，设计 20）。
    pub voice: crate::voice::Texts,
    /// `/theme` 开的框里的字。
    pub themes: crate::ui::themes::Texts,
    /// 新会话的人格框（蓝图「新会话：人格、工作区」）。
    pub persona_box: crate::ui::persona_list::Texts,
    /// 工作区那几句（「新会话：人格、工作区」第 4、5 条）。
    pub workspace: crate::transcript::workspace::Texts,
    /// `/sessions` 开的框里的字（蓝图「会话列表」）。
    pub sessions: crate::ui::session_list::Texts,
    /// `/model` 开的框里的字（「配置与模型」第 1 条）。
    pub model_panel: crate::ui::model_list::Texts,
    /// `/effort` 的框（`ui/effort_list.rs`）。
    pub effort: crate::ui::effort_list::Texts,
    /// 思考进行中那一行的字。
    pub thinking: String,
    /// 想完以后那一行的字。
    pub thought: String,
    /// 她还在写参数时那一行，`{name}` 是工具的显示名。
    pub prepare: String,
    /// 一步对着别的会话（参数里带着会话编号），`{id}` 是短编号。
    pub on_session: String,
    /// 知识库命中、读到的文档是第几页，`{page}` 是页码（核心 D-6 `detail`）。
    pub on_page: String,
    /// 一步的名字后面接结果给的来源（`human.fields.via`）：`{name}`、`{via}`（「网络搜索（Exa）」，2026-10-19 项目主人）。
    pub via: String,
    /// `/images` 的几句：关了、开了、终端本来就显示不了图、参数不认得。
    pub images: [String; 4],
    /// 留言发给父会话（`send_message` 的 `to` 是 `parent`）。
    pub to_parent: String,
    /// 留言带的附件，`{names}` 是文件名。
    pub attached: String,
    /// 正文不在底部时右下角浮着的那一段（`ui/bottom_button.rs`）。
    pub to_bottom: String,
    /// 预览放不下时最后一行，`{count}` 是省略了几行。
    pub omitted: String,
    /// 时间线收起那一行的字：界面语言是自动时换成语言表 `auto_summary` 那一种（英文），手动选了哪种照哪种（蓝图「时间线」第 17 条）。
    pub summary: Summary,
    /// 第一次打开的引导上的字（蓝图「第一次打开的引导」）。
    pub oobe: crate::oobe::Texts,
}

/// 全部配置。
#[derive(Debug, Clone)]
pub struct Config {
    /// 布局的数值。
    pub layout: Layout,
    /// 界面上的字。
    pub text: Texts,
    /// 斜杠命令。
    pub commands: Commands,
    /// 时间线的样子。
    pub timeline: Timeline,
    /// 代码着色：每种语言的关键字、注释记号。
    pub languages: Languages,
    /// 公式转 Unicode 的对照表。
    pub math: Math,
    /// 正文里的图。
    pub figures: FigureLook,
    /// 系统通知怎么弹、怎么响（`resources/notify.json`）。
    pub notify: NotifyLook,
    /// 附件认哪几种（`resources/attachments.json`）。
    pub attachments: AttachLook,
    /// `@` 文件列表的数值（`resources/mention.json`）。
    pub mention: MentionLook,
    /// 运行状态行的词库。
    pub pulse: Words,
    /// 运行状态行人自己加的词（`tui.status_words*`，跟着配置流换；换语言、换主题重读词库时不动）。
    pub status_words: crate::pulse::Own,
    /// 首页的吉祥物。
    pub mascot: Look,
    /// 第一次打开的引导的数值（`resources/oobe.json`）。
    pub oobe: crate::oobe::look::Look,
    /// 出厂的主题：名字和颜色，照登记的先后。
    pub themes: Vec<(String, Palette)>,
    /// 当前这一套图标（`/icons` 换的是它）。
    pub icons: Icons,
    /// 出厂的几套图标，照登记的先后。
    pub icon_sets: Vec<Icons>,
    /// 界面语言有哪几种（`/language` 的框照它列）。
    pub language_table: LanguageTable,
    /// 这一份照哪种语言读的。
    pub language: Language,
    /// 界面语言是自动（跟系统）的，不是手动选的：收起那一行照 `language_table.auto_summary` 那一种（蓝图「界面语言」）。
    pub auto: bool,
}

impl Config {
    /// 读编译时带进来的那一份，中文界面。
    ///
    /// # Errors
    ///
    /// JSON 写坏了、缺了字段时返回错误，说清是哪一份。
    #[cfg(test)]
    pub fn builtin() -> Result<Self, String> {
        let table = LanguageTable::builtin()?;
        Self::load(&table.find("zh").ok_or("languages.json 里没有中文")?, true).map(|c| *c)
    }

    /// 读编译时带进来的那一份，照 `language` 挑界面上的字、命令的说明、运行状态行的词（蓝图「界面语言」）。
    ///
    /// 另起一个线程读，读好的装在堆上交回来（蓝图「量尺」的栈）：界面上的字那几份结构很大，serde 拆它们一层层的栈帧加起来
    /// 近 300 KB；在主线程上拆，摸过的栈页一直算在终端头上，线程完了它的栈当场还掉。读好的这一份二十几 KB，照值经几层传，每层
    /// 都在栈上占一份，所以交回的、界面留着的（`App` 的 `config`）都是堆上的这一份。
    ///
    /// # Errors
    ///
    /// JSON 写坏了、缺了字段时返回错误，说清是哪一份；读的线程起不来也返回错误。
    pub fn load(language: &Language, auto: bool) -> Result<Box<Self>, String> {
        std::thread::scope(|scope| {
            let reading = std::thread::Builder::new()
                .name("config".into())
                .spawn_scoped(scope, || Self::read(language, auto).map(Box::new))
                .map_err(|e| format!("读配置的线程起不来：{e}"))?;
            reading
                .join()
                .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
        })
    }

    /// 在这个线程上读（[`Config::load`]）。
    fn read(language: &Language, auto: bool) -> Result<Self, String> {
        let table = LanguageTable::builtin()?;
        let (text_name, text_json) = localize::text(language)?;
        let mut text: Texts = parse(&text_name, &localize::shown(text_json))?;
        // 测试不看跑测试的终端是哪种（设计 5.3）。
        let var = |name: &str| (!cfg!(test)).then(|| std::env::var(name).ok()).flatten();
        crate::tips::fit(&mut text.tips, &mut text.home_placeholder, cfg!(unix), var);
        // 自动时收起那一行照语言表定的那一种（英文）；手动选了哪种照哪种（蓝图「时间线」第 17 条）。
        if auto && let Some(summary_language) = table.find(&table.auto_summary) {
            text.summary = localize::summary(&summary_language)?;
        }
        // 记号照现在的主题盖在 layout.json、timeline.json 上（蓝图「主题」第 2 条）。
        let theme = crate::sheet::whole();
        let layout: Layout = themed::themed(
            "layout",
            include_str!("../../resources/layout.json"),
            &theme,
        )?;
        let icon_sets = icons::builtin()?;
        let icons = icons::pick(&icon_sets, &layout.icons).ok_or("resources/icons/ 一套都没有")?;
        Ok(Self {
            layout,
            text,
            commands: localized(
                "commands.json",
                &localize::shown(include_str!("../../resources/commands.json")),
                language,
                &table,
            )?,
            timeline: themed::timeline(&theme)?,
            languages: parse("code.json", include_str!("../../resources/code.json"))?,
            math: parse("math.json", include_str!("../../resources/math.json"))?,
            figures: parse("figures.json", include_str!("../../resources/figures.json"))?,
            notify: parse("notify.json", include_str!("../../resources/notify.json"))?,
            mention: parse("mention.json", include_str!("../../resources/mention.json"))?,
            attachments: parse(
                "attachments.json",
                include_str!("../../resources/attachments.json"),
            )?,
            pulse: localized(
                "pulse.json",
                &localize::shown(include_str!("../../resources/pulse.json")),
                language,
                &table,
            )?,
            status_words: crate::pulse::Own::default(),
            mascot: parse("mascot.json", include_str!("../../resources/mascot.json"))?,
            oobe: parse("oobe.json", include_str!("../../resources/oobe.json"))?,
            themes: crate::theme::builtin()?,
            icons,
            icon_sets,
            language_table: table,
            language: language.clone(),
            auto,
        })
    }

    /// 时间线收起那一行照哪种语言写：自动时是语言表的 `auto_summary`（英文），手动选了哪种是哪种（蓝图「时间线」第 17 条）。
    pub fn summary_language(&self) -> &str {
        if self.auto
            && self
                .language_table
                .find(&self.language_table.auto_summary)
                .is_some()
        {
            &self.language_table.auto_summary
        } else {
            self.language.code()
        }
    }
}

fn parse<T: crate::from_json::Read>(name: &str, json: &str) -> Result<T, String> {
    crate::from_json::from_str(json).map_err(|e| format!("resources/{name} 读不懂：{e}"))
}

#[cfg(test)]
mod same;
#[cfg(test)]
mod tests;
