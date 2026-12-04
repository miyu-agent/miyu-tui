//! 输入框上边框右边写的（蓝图 `tui.md`「切进子会话」第 2 条、「输入框」第 14 条）：「这是哪个会话」的位置，看着子会话的写
//! 子代理是谁，不然人起过名字（`/rename`）的写会话标题。

use crate::config::Config;

/// 上边框右边写的（前后各空一格）：看着子代理的会话（`child` 是它的名字）写它是谁；不然人起过名字的（`named`：`/rename`
/// 改的，不是内核自动起的）写标题，长了截掉加 `…`（2026-10-13 项目主人定：照 Claude Code，标题不一直写）。
pub(super) fn border(
    child: Option<String>,
    named: Option<&str>,
    config: &Config,
) -> Option<String> {
    if let Some(title) = child {
        return Some(config.text.jobs.child_tag.replace("{title}", &title));
    }
    named.map(|t| {
        format!(
            " {} ",
            crate::cells::clip(t, config.layout.session_title_width)
        )
    })
}

#[cfg(test)]
mod tests {
    use super::border;
    use crate::config::Config;

    #[test]
    fn the_border_says_which_session_it_is() {
        // 「切进子会话」第 2 条：看着子会话时写子代理是谁；不然写人起的标题，长的截掉加「…」（2026-10-13 项目主人定）。
        let config = Config::builtin().unwrap();
        assert_eq!(
            border(Some("查资料".into()), Some("改过的名字"), &config).as_deref(),
            Some(" 子代理 · 查资料 ")
        );
        assert_eq!(
            border(None, Some("验收会话"), &config).as_deref(),
            Some(" 验收会话 ")
        );
        assert_eq!(border(None, None, &config), None, "内核起的、没标题的不写");
        let long = "很长".repeat(30);
        let shown = border(None, Some(&long), &config).unwrap();
        assert!(shown.ends_with("… "), "{shown}");
    }
}
