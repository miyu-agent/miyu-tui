//! 读核心的回应（蓝图「配置页」第 43c 条）：`package.search` 的一项（软件源里的包）、`package.list` 的一项（装着的包）、
//! `package.upgrades`、`package.info`。只取三页、预览块用得到的几格；没有的当没有，不报错。

use std::collections::HashMap;

use serde_json::Value;

/// 软件源里的一个包（`package.search` 的一项）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Remote {
    /// 编号。
    pub id: String,
    /// 名字（照连接的语言）；没有的照编号。
    pub name: String,
    /// 软件源里的版本。
    pub version: String,
    /// 一句说明。
    pub summary: String,
    /// 装着的那一份的版本（装着、没写版本的是空的字）；没装的是 `None`。
    pub installed: Option<String>,
    /// 拉黑的理由；没拉黑的是 `None`。
    pub blocked: Option<String>,
    /// 不支持本机系统（核心 PL-2 的 `unsupported`：`packages.other_systems` 开着时才列得出来）。
    pub unsupported: bool,
    /// 依赖的包的编号。
    pub depends: Vec<String>,
    /// 带了哪几样：种类、名字（索引的原样，照种类排）。
    pub provides: Vec<(String, Vec<String>)>,
    /// 哪个软件源：官方的是 `official`。
    pub source: String,
    /// 这一版第一次进索引的时刻（核心设计 54）。
    pub published: Option<String>,
    /// 一共下载过几次（核心设计 54）。
    pub downloads: Option<u64>,
    /// 近 7 天下载了几次（核心设计 54）。
    pub week: Option<u64>,
    /// 接入方式的标签（[`super::access`]）。
    pub access: Vec<&'static str>,
}

/// 装着的一个包（`package.list` 的一项）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Local {
    /// 编号。
    pub id: String,
    /// 名字；没有的照编号。
    pub name: String,
    /// 版本；没写的是空的。
    pub version: String,
    /// 一句说明。
    pub summary: String,
    /// 开着：有开关、开关关着的（`enabled: false`），卸掉的出厂包（`removed`）是假的。
    pub on: bool,
    /// 有后台页（`page: true`）。
    pub page: bool,
    /// 开着、进程被停了（核心 EX-9：`status` 是 `stopped`、`enabled` 是 `true`）：列表右边写「已停止」，和关着的分开。
    pub stopped: bool,
    /// 卸掉了的出厂、系统安装的包（`removed`）：空格照编号装回（`package.install {package}`），不是开。
    pub removed: bool,
    /// 它盖住的那一份（核心 SD-1）；没盖住别的是 `None`。
    pub covers: Option<Covered>,
    /// 接入方式的标签（[`super::access`]）。
    pub access: Vec<&'static str>,
    /// 筛的时候也认的字：包的英文名（核心 NS-1），带的功能的编号、名字、说明（`package.list` 的 `features`；联网搜索的功能编号 `web-search` 是英文的，
    /// 搜 `web` 靠它找得到，2026-11-17 项目主人验收第 10 条）。
    pub words: String,
}

/// 被上面一层盖住的那一份（核心 SD-1，`package.list` 一项的 `covered`）：不单列，并进认的那一行（2026-11-05 项目主人）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Covered {
    /// 它在哪一层：`shipped`、`distro`。
    pub layer: String,
    /// 它的版本；没写的是空的。
    pub version: String,
    /// 它比认的那一份新：卸掉认的那份就换回它。
    pub newer: bool,
}

/// 照光标要来的一个包的详情（`package.info`）：预览块照它写。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Info {
    /// 作者。
    pub author: Option<String>,
    /// 上游。
    pub upstream: Option<String>,
    /// 从哪来：照 [`came`]，`official`、`community`、`file`、`shipped`、`distro`、`unknown`，旧核心的 `local`，没装的 `source`。
    pub from: Option<String>,
    /// 装的时刻。
    pub installed: Option<String>,
    /// 装着的一共多少字节；没装的是安装后多少字节（`installed_size`）。
    pub size: Option<u64>,
    /// 要下多少字节（没装的）。
    pub download: Option<u64>,
    /// 依赖的包。
    pub depends: Vec<String>,
    /// 装着的包里依赖它的。
    pub required_by: Vec<String>,
    /// 带了哪几样：种类、名字。
    pub provides: Vec<(String, Vec<String>)>,
    /// 模型驱动会让供应商自己跑的工具（核心 HT-4 的 `hosted`）：驱动名、工具名。
    pub hosted: Vec<(String, Vec<String>)>,
    /// 扩展声明的能力的名字。
    pub needs: Vec<String>,
    /// 许可证（SPDX 短串，核心 PV-3：清单 `[package] license`）；没写的是 `None`。
    pub license: Option<String>,
}

fn text(v: &Value) -> Option<String> {
    v.as_str().filter(|s| !s.is_empty()).map(str::to_string)
}

fn ids(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str().map(str::to_string))
        .collect()
}

/// `provides` 是种类到名字：名字是数组、一个字、数、真假的都认（真假、数只写种类）。
fn provides(v: &Value) -> Vec<(String, Vec<String>)> {
    let Some(map) = v.as_object() else {
        return Vec::new();
    };
    let mut out: Vec<(String, Vec<String>)> = map
        .iter()
        // `command` 是第一个子命令、`commands` 是全部：有了全部的不再写第一个，不然「命令 memes」写两遍。驱动让供应商自己跑
        // 的工具另写一行（[`hosted`]）。
        .filter(|(kind, _)| !(*kind == "command" && map.contains_key("commands")))
        .filter(|(kind, _)| *kind != "hosted")
        .filter_map(|(kind, names)| {
            let names = match names {
                Value::Array(_) => ids(names),
                Value::String(s) => vec![s.clone()],
                Value::Object(o) => o.keys().cloned().collect(),
                Value::Bool(false) | Value::Null => return None,
                _ => Vec::new(),
            };
            Some((kind.clone(), names))
        })
        .collect();
    out.sort();
    out
}

/// 「包含」里的 `hosted`（核心 HT-4）：`{"<驱动名>": ["<工具名>", …]}`，照驱动名排；没有的是空的。
pub fn hosted(v: &Value) -> Vec<(String, Vec<String>)> {
    v["hosted"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(driver, tools)| (driver.clone(), ids(tools)))
        .filter(|(_, tools)| !tools.is_empty())
        .collect()
}

/// 读 `package.search` 的回应。
pub fn remotes(got: &Value) -> Vec<Remote> {
    got["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| {
            let id = text(&p["package"])?;
            Some(Remote {
                name: text(&p["name"]).unwrap_or_else(|| id.clone()),
                version: text(&p["version"]).unwrap_or_default(),
                summary: text(&p["summary"]).unwrap_or_default(),
                installed: p["installed"].as_str().map(str::to_string),
                blocked: text(&p["blocked"]),
                unsupported: p["unsupported"] == true,
                depends: ids(&p["depends"]),
                provides: provides(&p["provides"]),
                source: text(&p["source"]).unwrap_or_else(|| "official".into()),
                published: text(&p["published"]),
                downloads: p["downloads"].as_u64(),
                week: p["downloads_week"].as_u64(),
                access: super::access::of(p),
                id,
            })
        })
        .collect()
}

/// 读 `package.list` 的回应：照名字排（2026-10-31 项目主人选的一张平铺的表），一样的照编号。
/// 被盖住的那几份并进盖住它的那一行；同一个编号盖住了几份的（三层都有），记更新的那一份，都不更新的记上面那一层的。
pub fn locals(got: &Value) -> Vec<Local> {
    let mut covered: HashMap<String, Covered> = HashMap::new();
    for p in got["packages"].as_array().into_iter().flatten() {
        let (Some(id), Some(c)) = (text(&p["package"]), crate::core::shadowed(p)) else {
            continue;
        };
        let one = Covered {
            layer: text(&p["layer"]).unwrap_or_default(),
            version: text(&c["version"])
                .or_else(|| text(&p["version"]))
                .unwrap_or_default(),
            newer: c["newer"] == Value::Bool(true),
        };
        let keep = covered
            .get(&id)
            .is_some_and(|was| was.newer || (!one.newer && was.layer == "distro"));
        if !keep {
            covered.insert(id, one);
        }
    }
    let mut out: Vec<Local> = crate::core::live_packages(got)
        .filter_map(|p| {
            let id = text(&p["package"])?;
            Some(Local {
                name: text(&p["name"]).unwrap_or_else(|| id.clone()),
                version: text(&p["version"]).unwrap_or_default(),
                summary: text(&p["summary"]).unwrap_or_default(),
                on: p["enabled"] != Value::Bool(false) && p["removed"] != Value::Bool(true),
                page: p["page"] == Value::Bool(true),
                stopped: p["status"] == "stopped",
                removed: p["removed"] == Value::Bool(true),
                covers: covered.remove(&id),
                access: super::access::of(p),
                // 包的英文名也认（核心 NS-1 的 `name_en`，连接的语言不是英文的才有）。
                // 英文名字、英文的一句说明（核心 NS-1、PK-10，界面不是英文时才有）也拿来筛：搜 voice 找得到「朗读」（2026-12-02 主人）
                words: [
                    feature_words(p),
                    text(&p["name_en"]).unwrap_or_default(),
                    text(&p["summary_en"]).unwrap_or_default(),
                ]
                .join("\n"),
                id,
            })
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
    out
}

/// 一个包带的功能（`features`：`{id, name, summary?}`）的字，一行一样。
fn feature_words(p: &Value) -> String {
    let fields = |f: &Value| ["id", "name", "summary"].map(|k| text(&f[k]).unwrap_or_default());
    p["features"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(fields)
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// 读 `package.upgrades` 的回应：能升的，编号到新版本。
pub fn upgrades(got: &Value) -> HashMap<String, String> {
    got["upgrades"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|u| Some((text(&u["package"])?, text(&u["to"]).unwrap_or_default())))
        .collect()
}

/// 从哪来（核心 PK-6）：装着的照 `source`（official、community、file、shipped、distro、unknown，比 `from` 分得细，社区的不当
/// 成官方），旧核心没有的照 `from`；没装的（`from` 是 `source`）的 `source` 是软件源的名字，照旧读 `from`。
pub fn came(got: &Value) -> Option<String> {
    if got["from"] == "source" {
        return text(&got["from"]);
    }
    text(&got["source"]).or_else(|| text(&got["from"]))
}

/// 读 `package.info` 的回应。
pub fn info(got: &Value) -> Info {
    let needs = got["capabilities"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| {
            text(&c["name"])
                .or_else(|| text(&c["id"]))
                .or_else(|| text(c))
        })
        .collect();
    let contains = if got["contains"].is_object() {
        &got["contains"]
    } else {
        &got["provides"]
    };
    Info {
        author: text(&got["author"]),
        upstream: text(&got["upstream"]),
        from: came(got),
        installed: text(&got["installed"]),
        size: got["size"]
            .as_u64()
            .or_else(|| got["installed_size"].as_u64()),
        download: got["download"].as_u64(),
        depends: ids(&got["depends"]),
        required_by: ids(&got["required_by"]),
        // 装着的那一份「包含」叫 `contains`（核心 CM-1，形状同装之前看一眼的）；软件源那一份照旧 `provides`（索引的形状）。
        provides: provides(contains),
        // 装着的在 `contains` 里；没装的照软件源，`hosted` 在最外层（核心 RB-1，索引原样）。
        hosted: Some(hosted(contains))
            .filter(|h| !h.is_empty())
            .unwrap_or_else(|| hosted(got)),
        needs,
        license: text(&got["license"]),
    }
}

#[cfg(test)]
mod tests;
