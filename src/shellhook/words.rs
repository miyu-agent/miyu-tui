//! shellhook 给人看的字：一种语言一份（`resources/shellhook/text/<代码>.json`），界面语言照终端界面的认法（蓝图 `tui.md`
//! 「界面语言」）。

/// 每种语言的字，编译时带进来；和终端界面的 `text/` 一样多（测试查）。
pub const TEXTS: &[(&str, &str)] = &[
    ("zh", include_str!("../../resources/shellhook/text/zh.json")),
    ("en", include_str!("../../resources/shellhook/text/en.json")),
    ("ja", include_str!("../../resources/shellhook/text/ja.json")),
];

/// 一种语言的字。`{path}`、`{shell}`、`{program}` 印的时候换掉。
#[derive(Debug, Clone)]
#[cfg_attr(test, derive(serde::Deserialize, PartialEq))]
#[cfg_attr(test, serde(deny_unknown_fields))]
pub struct Words {
    pub installed: String,
    pub updated: String,
    pub foreign: String,
    pub removed: String,
    pub not_installed: String,
    /// fish 的 `conf.d/miyu.fish` 在，认不出是旧版的（`{path}`）：没动它。
    pub old_hook: String,
    /// 旧版那一段还在启动文件里（`{path}` 第 `{first}`–`{last}` 行，`{shell}`），装上时会备份后清掉。
    pub old_block: String,
    /// 旧版 fish 的文件、链接还在（`{path}`、`{shell}`），装上时会备份后清掉。
    pub old_file: String,
    /// 启动文件 `{path}` 第 `{line}` 行是旧版那一段的开头，没有结尾：没动它。
    pub old_unclosed: String,
    /// 读不了 `{path}`（`{reason}`），看不出有没有旧版那一份。
    pub old_unreadable: String,
    /// 清掉了 `{path}` 第 `{first}`–`{last}` 行，原文件备份在 `{backup}`。
    pub old_cleaned_block: String,
    /// 旧版 fish 的文件 `{path}` 改名成了 `{backup}`。
    pub old_cleaned_file: String,
    /// 删掉了旧版 fish 的链接 `{path}`（原来指到 `{target}`）。
    pub old_cleaned_link: String,
    /// 没清掉旧版的 `{path}`（`{reason}`）：原样不动。
    pub old_failed: String,
    /// 备份成了，`{path}` 没改成（`{reason}`），备份留在 `{backup}`。
    pub old_failed_kept: String,
    /// 备份 `{backup}` 读回来和原文件不一样。
    pub old_backup_differs: String,
    /// LiteMiyu 那一段在 `{path}` 第 `{first}`–`{last}` 行（蓝图「LiteMiyu 那一份」）。
    pub lite_found_block: String,
    /// LiteMiyu 的 fish 文件 `{path}`。
    pub lite_found_file: String,
    /// 终端里问要不要替换，后面等人答。
    pub lite_ask: String,
    /// 人没答应：没装，`{replace}` 是带 `--replace` 的命令。
    pub lite_declined: String,
    /// 脚本里调的：没装，`{uninstall}`、`{install}`、`{replace}` 是能复制的命令。
    pub lite_commands: String,
    /// `litemiyu` 不在 PATH 上：不问，直接停用。
    pub lite_no_program: String,
    /// 调 `{command}` 停用了。
    pub lite_uninstalled: String,
    /// 调 `{command}` 没成（`{reason}`），改为自己停用。
    pub lite_uninstall_failed: String,
    /// 自己去掉了 `{path}` 第 `{first}`–`{last}` 行，原文件备份在 `{backup}`。
    pub lite_cut: String,
    /// fish 的文件 `{path}` 改名成了 `{backup}`。
    pub lite_moved: String,
    /// `{path}` 第 `{line}` 行是开头、没有结尾：没动、没装。
    pub lite_unclosed: String,
    /// 没停用 `{path}`（`{reason}`）：原样没动、没装。
    pub lite_failed: String,
    /// 备份成了、`{path}` 没改成（`{reason}`），备份留在 `{backup}`，没装。
    pub lite_failed_kept: String,
    /// 引导里那个选项的名字。
    pub lite_choice: String,
    /// 引导里没装时说的：选 `{choice}` 会先停用再装。
    pub lite_setup: String,
    pub unknown_shell: String,
    pub status_installed: String,
    pub status_missing: String,
    pub status_foreign: String,
    pub status_stale: String,
    pub no_program: String,
    /// PowerShell 的执行策略不让加载启动文件（`{policy}`）。
    pub ps_policy: String,
    /// 这个终端还没和她说过话：斜杠命令没有会话可办。
    pub no_session: String,
    /// 这句话放不进协议的一行（1 MiB），没发（`{size}` 是多大，施工 YC-11）。
    pub too_long: String,
    /// 太长的话转成文字附件发出去了（`{name}` 附件的名字，施工 YC-11）。
    pub too_long_attached: String,
    /// 终端、核心都不认的斜杠命令（`{name}` 不带 `/`，排期第 34 条）。
    pub unknown_command: String,
    /// 这个 shell 里的脚本是升级以前印的：重开终端。
    pub stale_hook: String,
    /// 闲置久了换了新会话（`{ago}` 是隔了多久）。
    pub renewed: String,
    /// 隔了多久的写法。
    pub units: Units,
    /// 斜杠命令在 shell 里不做（`{name}`）。
    pub slash_skipped: String,
    /// 斜杠命令在 shell 里还没做（`{name}`）。
    pub slash_pending: String,
    /// `/new` 开好了。
    pub slash_new: String,
    /// `/model` 换好了（`{name}`）。
    pub slash_model: String,
    /// `/theme` 换好了（`{name}`）。
    pub slash_theme: String,
    /// `/effort` 改好了（`{level}`）。
    pub slash_effort: String,
    /// `/restore` 恢复了。
    pub slash_restored: String,
    /// `/sessions` 换好了（`{title}`）。
    pub slash_sessions: String,
    /// `/persona`、`/preset` 写好了（`{name}`）。
    pub slash_persona: String,
    pub slash_preset: String,
    /// `doctor` 每一条前面的记号：好的、不好的。
    pub doctor_ok: String,
    pub doctor_bad: String,
    /// `doctor`：核心连得上、连不上（`{reason}`）。
    pub doctor_core_ok: String,
    pub doctor_core_bad: String,
    /// `doctor`：终端是不是真彩色。
    pub doctor_truecolor_ok: String,
    pub doctor_truecolor_bad: String,
    /// `doctor`：问不问得到终端的字色、底色（2026-12-06 主人在 Omarchy 上取不到终端颜色：和 16 色分开报）。
    pub doctor_ground_ok: String,
    pub doctor_ground_bad: String,
    /// `doctor`：终端的 16 色答全了、只答了几个（`{count}`）、一个都没答。
    pub doctor_colors_ok: String,
    pub doctor_colors_part: String,
    pub doctor_colors_bad: String,
    /// `doctor`：设了 `MIYU_TUI_COLOR_DEBUG` 时印终端的原始回话（`{raw}`，控制字符写成 `\e` 这样）；没回话的那一句。
    pub doctor_colors_raw: String,
    pub doctor_colors_silent: String,
    /// `doctor`：标准输出不是终端（重定向进了文件），问句终端收不到。
    pub doctor_colors_no_tty: String,
    /// `doctor`：读剪贴板用哪个命令（`{tool}`）、一个都没有。
    pub doctor_clip_ok: String,
    pub doctor_clip_bad: String,
    /// 带的参数没写全、对得上几个（`{query}`）：后面一行一个列对得上的。
    pub slash_ambiguous: String,
    /// 带的参数什么都没对上（`{query}`）。
    pub slash_no_match: String,
}

crate::from_json::record! {
    Words, deny {
        installed, updated, foreign, removed, not_installed, old_hook, old_block, old_file,
        old_unclosed, old_unreadable, old_cleaned_block, old_cleaned_file, old_cleaned_link,
        old_failed, old_failed_kept, old_backup_differs, lite_found_block, lite_found_file,
        lite_ask, lite_declined, lite_commands, lite_no_program, lite_uninstalled,
        lite_uninstall_failed, lite_cut, lite_moved, lite_unclosed, lite_failed, lite_failed_kept,
        lite_choice, lite_setup, unknown_shell, status_installed,
        status_missing, status_foreign, status_stale, no_program, ps_policy, no_session, too_long,
        too_long_attached, unknown_command, stale_hook, renewed, units, slash_skipped,
        slash_pending, slash_new, slash_model, slash_theme, slash_effort, slash_restored,
        slash_sessions, slash_persona, slash_preset, doctor_ok, doctor_bad, doctor_core_ok,
        doctor_core_bad, doctor_truecolor_ok, doctor_truecolor_bad, doctor_ground_ok,
        doctor_ground_bad, doctor_colors_ok, doctor_colors_part, doctor_colors_bad, doctor_colors_raw,
        doctor_colors_silent, doctor_colors_no_tty, doctor_clip_ok, doctor_clip_bad, slash_ambiguous, slash_no_match,
    }
}

/// 分钟、小时、天的写法，`{n}` 换成数。
#[derive(Debug, Clone)]
#[cfg_attr(test, derive(serde::Deserialize, PartialEq))]
#[cfg_attr(test, serde(deny_unknown_fields))]
pub struct Units {
    pub minutes: String,
    pub hours: String,
    pub days: String,
}

crate::from_json::record! { Units, deny { minutes, hours, days } }

impl Words {
    /// 照环境认界面语言，取那一份。
    ///
    /// # Errors
    ///
    /// 语言表、这一份字读不懂（编进来的资源坏了）。
    pub fn detect() -> Result<Self, String> {
        let table = crate::language::LanguageTable::builtin()?;
        let language = table.detect(|name| std::env::var(name).ok());
        Self::of(language.code())
    }

    /// 这种语言的那一份；没编进来的照中文。
    ///
    /// # Errors
    ///
    /// 那一份读不懂。
    pub fn of(code: &str) -> Result<Self, String> {
        let (name, json) = TEXTS
            .iter()
            .find(|(c, _)| *c == code)
            .or_else(|| TEXTS.first())
            .ok_or("resources/shellhook/text/ 一份都没有")?;
        crate::from_json::from_str(json)
            .map_err(|e| format!("resources/shellhook/text/{name}.json：{e}"))
    }
}

/// 把模板里的 `{名字}` 换成值。
pub fn fill(template: &str, values: &[(&str, &str)]) -> String {
    values
        .iter()
        .fold(template.to_string(), |text, (name, value)| {
            text.replace(&format!("{{{name}}}"), value)
        })
}

#[cfg(test)]
mod same {
    #[test]
    fn words_read_the_same_as_serde() {
        // 施工 LW-9：新读法和 serde 派生的旧读法逐份比，再加写坏的样本。
        for (code, json) in super::TEXTS {
            let label = format!("shellhook/text/{code}.json");
            let (count, broken) = crate::from_json::tests::resource::<super::Words>(&label, json);
            assert!(count > 0 && broken > 0, "{label}");
        }
    }
}
