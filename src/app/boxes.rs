//! 开着的框和整屏页（蓝图 `app.md` 的 `boxes` 块）：后台面板、会话列表、`/model`、`/effort`、`/usage` 的框，配置页、
//! 第一次打开的引导，和它们交给编辑器写的那份、引导走没走过的标记。

/// 开着的框和整屏页。
#[derive(Default)]
pub struct Boxes {
    /// 开着的面板（后台）。
    pub panel: Option<super::Panel>,
    /// `/export` 开着时的框：导哪个会话、第几步、估的（`export.rs`）。
    pub export: Option<super::ExportBox>,
    /// `/sessions` 开着时的会话列表（`switch.rs`）。
    pub session_list: Option<crate::session_list::SessionList>,
    /// `/model` 开着时的框（`models.rs`）。
    pub model_list: Option<crate::model_list::ModelList>,
    /// `/effort` 框里那个模型的几级；还没交回来的是 `None`（`effort.rs`）。
    pub efforts: Option<crate::core::Efforts>,
    /// `/effort` 框里那个模型当前配置的默认档位：按 `Enter` 时用来跳过无变化的重复写入。
    pub effort_default: Option<String>,
    /// `/effort 档位` 带的那个词：交回来以后照它直接换，对不上的照常开框（2026-12-05 照 LiteMiyu）。
    pub effort_want: Option<String>,
    /// `/usage` 框读回来的（开着才有）。
    pub usage: Option<super::usage::UsageData>,
    /// `/tool-list` 框读回来的（开着才有；拒了的是核心的原话）。
    pub tools: Option<Result<Vec<crate::ui::tool_list::Tool>, String>>,
    /// `/context` 框读回来的（开着才有）。
    pub context: Option<crate::ui::context_box::ContextData>,
    /// 开着的配置页（`/config`、`--page config`，蓝图「配置页」）：开着时整屏归它。
    pub settings: Option<crate::settings::Settings>,
    /// 开着的配色框（`/theme`）：打开以前用的哪种、列哪几种（`theme_box.rs`）。
    pub theme_box: Option<super::theme_box::ThemeBox>,
    /// 开着的扩展整页（蓝图「界面块」第 2 条）：开着时整屏归它，`Esc` 回去。
    pub widget_page: Option<crate::widgets::PageView>,
    /// 开着的「文件修改」那一页（`files_page.rs`，check 9）：开着时整屏归它，`Esc` 回去。
    pub files_page: Option<super::FilesPage>,
    /// 人格框、预设框里按 `e` 开的详情窗关了回哪个框、停哪一行（`pick_edit.rs`）。
    pub pick_back: Option<(super::new_session::Kind, usize)>,
    /// 框里按 `a` 新建成了的：下一回读到的列表里光标停在它上面（`pick_edit.rs`）。
    pub pick_focus: Option<(super::new_session::Kind, String)>,
    /// 配置页交给编辑器的提示词写在哪个临时文件（`settings.rs`）。
    pub settings_prompt: Option<std::path::PathBuf>,
    /// 第一次打开的引导；没开是 `None`（`oobe.rs`）。
    pub oobe: Option<crate::oobe::Oobe>,
    /// 引导交给编辑器的字写在哪个临时文件（`oobe.rs`）。
    pub oobe_editing: Option<std::path::PathBuf>,
    /// 读过 `ui.welcomed` 了：一次启动只读一次（「第一次打开的引导」第 1 条）。
    pub welcome_checked: bool,
    /// `ui.welcomed` 问到了（或者连不上核心）：这以前不画首页（[`super::seen::Seen::welcome_pending`]）。
    pub welcome_known: bool,
    /// 人格列表到了（或者连不上核心）：首页的头像、跟随头像的主色照它，这以前也不画首页，免得先闪一下吉祥物和 tokyonight
    /// （2026-10-15 冷启动查出）。
    pub personas_known: bool,
    /// `/status` 开着时问来的这个会话每个模型的用量（`app/status.rs`）。
    pub status_models: Vec<crate::core::UsageRow>,
    /// 这一回在等进已有的会话（`--resume`，或者上一回起来进了已有的会话、头一次连上进了的）：开头不问人格、预设，照常
    /// 画输入框（`start_entered.rs`）。
    pub entering: bool,
    /// `--resume` 的会话还没接上：恢复命令先报着它，不当成没有会话清掉（`start_entered.rs` 的 `resume`）。
    pub resuming: bool,
    /// 这一回头一次连上的结果（进没进已有的会话）看过了（`start_entered.rs`）。
    pub entered_known: bool,
}
