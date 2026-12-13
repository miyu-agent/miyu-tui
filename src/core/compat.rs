//! 运行期最低核心版本检查（核心设计 `74-组件独立发版.md` IR-1）：握手收到 `core.version` 时，对照 `tui/package.toml`
//! 声明的 `[package] miyu` 下限；若核心版本过旧，在握手阶段明确报错。开发版 `0.0.0` 或旧握手未携带 `core.version` 时视为兼容。

use std::cmp::Ordering;

use serde_json::Value;

/// 内嵌的 `tui/package.toml` 清单原文。
const MANIFEST: &str = include_str!("../../tui/package.toml");

/// 核对握手回应 `reply` 中的 `core.version` 是否满足本包声明的最低核心版本。
/// 不满足时返回 `(running, required)`。
///
/// 核心握手回应自 `v2026.12.0` 起携带 `core.version`；早期核心未返回该字段时返回 `None`（视为兼容）。
pub(super) fn core_too_old(reply: &Value) -> Option<(String, String)> {
    let running = reply.get("core")?.get("version")?.as_str()?;
    let required = declared_miyu(MANIFEST)?;
    needs_newer(running, required).then(|| (running.to_string(), required.to_string()))
}

/// 核对最低核心版本并按界面语言生成拒绝提示（优先取握手回应 `language`，缺失时回退 `locale`）。
/// 明确区分「磁盘核心已升级但常驻进程未重启」与「核心本身过旧需要升级」。
pub(super) fn core_too_old_message(reply: &Value, locale: &str) -> Option<String> {
    let (running, required) = core_too_old(reply)?;
    let zh = match reply.get("language").and_then(Value::as_str) {
        Some("zh") => true,
        Some(_) => false,
        None => locale.starts_with("zh"),
    };
    let message = if zh {
        format!(
            "正在运行的 Miyu 核心是 {running}，这个界面需要 {required} 或更高版本。已经升级过的，运行 miyu core stop 后重新打开；没升级的请先升级 Miyu。"
        )
    } else {
        format!(
            "The running Miyu core is {running}; this interface needs {required} or newer. If you already upgraded, run \"miyu core stop\" and open it again. Otherwise upgrade Miyu first."
        )
    };
    Some(message)
}

/// 从 `package.toml` 原文读取 `[package]` 下的 `miyu = "..."`。
fn declared_miyu(manifest: &str) -> Option<&str> {
    let mut in_package = false;
    for raw in manifest.lines() {
        let line = raw.trim();
        if line.starts_with('[') {
            in_package = line == "[package]";
            continue;
        }
        if !in_package || line.starts_with('#') {
            continue;
        }
        if let Some(rest) = line.strip_prefix("miyu") {
            let rest = rest.trim_start();
            if let Some(value) = rest.strip_prefix('=') {
                let value = value.split('#').next()?.trim();
                if let Some(value) = value.strip_prefix('"').and_then(|s| s.strip_suffix('"'))
                    && !value.is_empty()
                {
                    return Some(value);
                }
            }
        }
    }
    None
}

/// `running` 是否低于 `required`（`0.0.0` 开发版视为最新；任一边解析失败视为兼容）。
fn needs_newer(running: &str, required: &str) -> bool {
    let (Some(run), Some(req)) = (parse_semver(running), parse_semver(required)) else {
        return false;
    };
    if run.0 == [0, 0, 0] && run.1.is_none() {
        return false;
    }
    cmp_semver(&run, &req) == Ordering::Less
}

/// 解析 `major.minor.patch[-pre]`。
fn parse_semver(text: &str) -> Option<([u64; 3], Option<&str>)> {
    let text = text.split('+').next()?;
    let (core, pre) = match text.split_once('-') {
        Some((core, pre)) if !pre.is_empty() => (core, Some(pre)),
        Some(_) => return None,
        None => (text, None),
    };
    let mut parts = core.split('.');
    let a = parts.next()?.parse().ok()?;
    let b = parts.next()?.parse().ok()?;
    let c = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some(([a, b, c], pre))
}

/// 按 SemVer 顺序比较两个版本（正式版高于同核心号的预发布版）。
fn cmp_semver(a: &([u64; 3], Option<&str>), b: &([u64; 3], Option<&str>)) -> Ordering {
    a.0.cmp(&b.0).then_with(|| match (a.1, b.1) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(ap), Some(bp)) => cmp_pre(ap, bp),
    })
}

/// 预发布段按 SemVer 逐段比对：纯数字段按数值比较（`rc.10 > rc.2`），数字段排在字母段前。
fn cmp_pre(a: &str, b: &str) -> Ordering {
    let mut ai = a.split('.');
    let mut bi = b.split('.');
    loop {
        match (ai.next(), bi.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) => {
                let ord = match (x.parse::<u64>(), y.parse::<u64>()) {
                    (Ok(xn), Ok(yn)) => xn.cmp(&yn),
                    (Ok(_), Err(_)) => Ordering::Less,
                    (Err(_), Ok(_)) => Ordering::Greater,
                    (Err(_), Err(_)) => x.cmp(y),
                };
                if ord != Ordering::Equal {
                    return ord;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn detects_outdated_core_and_allows_dev_or_matching_core() {
        assert!(declared_miyu(MANIFEST).is_some());
        assert_eq!(
            declared_miyu("[package]\nmiyu = \"2026.12.0\" # min core\n"),
            Some("2026.12.0")
        );
        assert!(needs_newer("2026.11.0", "2026.12.0"));
        assert!(needs_newer("2026.12.0-rc.1", "2026.12.0"));
        assert!(needs_newer("2026.12.0-rc.2", "2026.12.0-rc.10"));
        assert!(!needs_newer("2026.12.0-rc.10", "2026.12.0-rc.2"));
        assert!(!needs_newer("2026.12.0", "2026.12.0"));
        assert!(!needs_newer("2026.12.5", "2026.12.0"));
        assert!(!needs_newer("0.0.0", "2026.12.0"));
        assert_eq!(core_too_old(&json!({"protocol": 1})), None);
        assert!(core_too_old(&json!({"core": {"version": "2026.1.0"}})).is_some());
        let zh = core_too_old_message(
            &json!({"language": "zh", "core": {"version": "2026.1.0"}}),
            "en_US.UTF-8",
        )
        .expect("old core produces Chinese message");
        assert!(
            zh.contains("miyu core stop")
                && !zh.contains("miyu core restart")
                && zh.contains("升级 Miyu"),
            "{zh}"
        );
        let en = core_too_old_message(
            &json!({"language": "en", "core": {"version": "2026.1.0"}}),
            "zh_CN.UTF-8",
        )
        .expect("old core produces English message");
        assert!(
            en.contains("miyu core stop")
                && !en.contains("miyu core restart")
                && en.contains("upgrade Miyu"),
            "{en}"
        );
    }
}
