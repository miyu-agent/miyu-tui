//! 资源文件盖上主题（蓝图 `tui.md`「主题」第 2 条）：`layout.json`、`timeline.json` 里的记号照主题那一节盖；换了主题照新的
//! 重读这两份。

use super::{Config, Timeline};

/// 出厂的 `timeline.json`：只留数和行为，记号在主题里。
const TIMELINE: &str = include_str!("../../resources/timeline.json");

impl Config {
    /// 换了主题（`theme` 是整份）：`layout`、`timeline` 照它重读。终端自己的配置项盖过的那几格（吉祥物、时间线的开关）
    /// 由调用的再盖一遍。
    ///
    /// # Errors
    ///
    /// 盖上以后读不懂时什么都不换，交回那一句。
    pub fn retheme(&mut self, theme: &serde_json::Value) -> Result<(), String> {
        let layout = themed("layout", include_str!("../../resources/layout.json"), theme)?;
        let timeline = timeline(theme)?;
        self.layout = layout;
        self.timeline = timeline;
        Ok(())
    }
}

/// `timeline.json` 盖上主题再读。主题把转圈的帧写成空表（作者想不要转圈）时照默认主题的帧：空表读得成、不算读不成，
/// 画转圈的几处却没有帧可取，主题又会被记住，以后每次一画转圈就崩（2026-11-28 审计第三批 MT-32，蓝图「主题」第 3 条）。
///
/// # Errors
///
/// 盖上以后读不懂时交回那一句。
pub(super) fn timeline(theme: &serde_json::Value) -> Result<Timeline, String> {
    let mut timeline: Timeline = themed("timeline", TIMELINE, theme)?;
    if timeline.spinner.is_empty() {
        let builtin: Timeline = themed("timeline", TIMELINE, &crate::sheet::default_value())?;
        timeline.spinner = builtin.spinner;
    }
    Ok(timeline)
}

/// `resources/<name>.json` 盖上主题里同名的那一节再读。
pub(super) fn themed<T: crate::from_json::Read>(
    name: &str,
    json: &str,
    theme: &serde_json::Value,
) -> Result<T, String> {
    let value = crate::sheet::overlay(json, name, theme)
        .map_err(|e| format!("resources/{name}.json 读不懂：{e}"))?;
    crate::from_json::from_value(value)
        .map_err(|e| format!("resources/{name}.json 盖上主题读不懂：{e}"))
}
