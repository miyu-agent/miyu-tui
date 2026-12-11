//! 软件包列表的推送（核心 F-8 三补、9-8 七补）：订阅 `packages` 流，只听「工具目录变了」：装、卸、改了包（`package.changed`，
//! 包里的脚本、MCP 服务跟着变），系统配置里的 MCP 服务（`mcp.changed`）。变了重取给人看的字（`human.get`）和软件包列表
//! （`package.list`），新工具的显示名、包的图标跟着换。

use std::io;
use std::path::PathBuf;

use serde_json::{Value, json};

use super::rpc::Rpc;

/// `package.list` 里的一个包，终端用到的几格。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageEntry {
    /// 包的编号。
    pub id: String,
    /// 放状态的目录。
    pub state: Option<PathBuf>,
    /// 清单 `[package] icon` 写的 Lucide 图标名；没写的是 `None`。
    pub icon: Option<String>,
    /// 给人看的名字（照连接的语言）；没有的是 `None`。
    pub name: Option<String>,
    /// 它在的组（核心 BS-1下上，出厂的十八个在「基础系统」里）：编号、名字（照连接的语言，回应顶上的 `groups` 查）；不在组里的、
    /// 旧核心的是 `None`。在几个组里的取第一个。
    pub group: Option<(String, String)>,
    /// 它列进会话列表的场所会话的组名（核心 VL-1 的 `connection.sessions`，照连接的语言）；没声明的是 `None`。
    pub sessions: Option<String>,
}

/// `package.list` 的一项被上面一层盖住时的那一格 `{by, version, over, newer}`（核心 SD-1）；认的那份是 `None`。核心
/// SD-1补把它从 `covered` 改名 `shadowed`，两个都认；只认对象：认的那份也可能带 `covered: true`（F-9补，包里的 MCP 全被
/// 同名自制服务替代），那不是被盖住。
pub fn shadowed(package: &Value) -> Option<&Value> {
    ["shadowed", "covered"]
        .into_iter()
        .map(|key| &package[key])
        .find(|v| v.is_object())
}

/// `package.list` 回应里认的那几份（核心 SD-1）：同一个编号几层都有时，被上面一层盖住的那份另列一项、不加载，读包的
/// 地方都跳过它，不然同一个包多出一份（`find` 还可能先找到被盖住的那份）。
pub fn live_packages(got: &Value) -> impl Iterator<Item = &Value> {
    got["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| shadowed(p).is_none())
}

/// `package.list` 的一项开着（核心 UX-1补：每个包都有开关，`enabled` 是假的就是关着，它带来的一切都不在）；没写的当开着。
pub fn switched_on(package: &Value) -> bool {
    package["enabled"] != Value::Bool(false)
}

/// 读 `package.list` 的回应；没有编号的那一项不要。
pub(super) fn listed(result: &Value) -> Vec<PackageEntry> {
    let names: std::collections::HashMap<&str, &str> = result["groups"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|g| Some((g["id"].as_str()?, g["name"].as_str().or(g["id"].as_str())?)))
        .collect();
    live_packages(result)
        .filter_map(|p| {
            Some(PackageEntry {
                id: p["package"].as_str()?.to_string(),
                state: p["state"].as_str().map(PathBuf::from),
                icon: p["icon"]
                    .as_str()
                    .filter(|i| !i.is_empty())
                    .map(str::to_string),
                name: p["name"].as_str().map(str::to_string),
                group: p["groups"][0].as_str().map(|g| {
                    let name = names.get(g).copied().unwrap_or(g);
                    (g.to_string(), name.to_string())
                }),
                // 组名是包写的：图格字、控制字符这种外来的读进来时就去掉（同会话标题，T5-3）。
                sessions: p["connection"]["sessions"]
                    .as_str()
                    .filter(|n| !n.trim().is_empty())
                    .map(|n| crate::tabs::printable(n).into_owned()),
            })
        })
        .collect()
}

/// 订阅 `packages` 流，交回请求编号；老核心不认的回错误，不用说（`take.rs`）。
pub(super) async fn follow(rpc: &mut Rpc) -> io::Result<String> {
    rpc.send("subscribe", json!({"stream": "packages"})).await
}

/// 这条推送说工具目录变了。
pub(super) fn tools_changed(message: &Value) -> bool {
    matches!(
        message["method"].as_str(),
        Some("package.changed" | "mcp.changed")
    )
}

/// 装包的进度：只推给发起装的那个连接（核心 G-4 上）。下载开始、结束各一次，中间最多 200 毫秒一次；核心 IN-3 起照 pacman
/// 分三段，先全部下完，再逐个核对、逐个装，核对、装之前各推一次。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Progress {
    /// 哪个包。
    pub package: String,
    /// 到了哪一段。
    pub stage: Stage,
    /// 下了多少字节。
    pub done: u64,
    /// 一共多少字节。
    pub total: u64,
}

/// 装包到了哪一段（`package.progress` 的 `stage`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// 下载，带下了多少、一共多少。
    Download,
    /// 核对 SHA-256。
    Verify,
    /// 装。
    Install,
}

/// 读 `package.progress {"package", "stage"?, "done"?, "total"?}`：没写 `stage` 的（核心 IN-3 以前）当下载；认不出的段、
/// 别的推送是 `None`。
pub(super) fn progress(message: &Value) -> Option<super::Update> {
    if message["method"] != "package.progress" {
        return None;
    }
    let params = &message["params"];
    let stage = match params["stage"].as_str() {
        None | Some("download") => Stage::Download,
        Some("verify") => Stage::Verify,
        Some("install") => Stage::Install,
        Some(_) => return None,
    };
    Some(super::Update::PackageProgress(Progress {
        package: params["package"].as_str()?.to_string(),
        stage,
        done: params["done"].as_u64().unwrap_or(0),
        total: params["total"].as_u64().unwrap_or(0),
    }))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{PackageEntry, listed, progress, tools_changed};
    use crate::core::Update;

    #[test]
    fn download_progress_is_read_from_its_own_notification() {
        let push = json!({"method": "package.progress",
            "params": {"package": "embed", "done": 1024, "total": 4096}});
        let want = super::Progress {
            package: "embed".into(),
            stage: super::Stage::Download,
            done: 1024,
            total: 4096,
        };
        assert!(matches!(progress(&push), Some(Update::PackageProgress(got)) if got == want));
        assert!(progress(&json!({"method": "package.changed", "params": {}})).is_none());
    }

    /// 核心 IN-3 起带 `stage`：核对、装的那一次不带字节数；认不出的段不收。
    #[test]
    fn the_stage_is_read_and_an_unknown_one_is_dropped() {
        let stage = |stage: &str| {
            let push = json!({"method": "package.progress",
                "params": {"package": "embed", "stage": stage, "index": 1, "count": 1}});
            match progress(&push) {
                Some(Update::PackageProgress(got)) => Some(got.stage),
                _ => None,
            }
        };
        assert_eq!(stage("download"), Some(super::Stage::Download));
        assert_eq!(stage("verify"), Some(super::Stage::Verify));
        assert_eq!(stage("install"), Some(super::Stage::Install));
        assert_eq!(stage("unpack"), None);
    }

    /// 核心 SD-1：同编号几层都有时，被盖住的那份另列一项、带 `covered`；读包的地方只认上面那份。
    #[test]
    fn a_covered_copy_is_not_listed_twice() {
        let got = json!({"packages": [
            {"package": "im", "layer": "distro", "state": "/s/old",
             "covered": {"by": "home", "version": "1.3.0", "over": "1.2.0", "newer": true}},
            {"package": "im", "layer": "home", "state": "/s/im"},
        ]});
        let ids: Vec<_> = listed(&got).into_iter().map(|p| p.state).collect();
        assert_eq!(ids, [Some("/s/im".into())]);
        assert_eq!(super::live_packages(&got).count(), 1);
        // SD-1补改名 `shadowed`；认的那份带 `covered: true`（F-9补：包里的 MCP 全被自制的替代）不是被盖住。
        let got = json!({"packages": [
            {"package": "im", "layer": "distro",
             "shadowed": {"by": "home", "version": "1.3.0", "over": "1.2.0", "newer": true}},
            {"package": "im", "layer": "home", "covered": true},
        ]});
        let live: Vec<_> = super::live_packages(&got).map(|p| &p["layer"]).collect();
        assert_eq!(live, ["home"]);
    }

    #[test]
    fn the_list_gives_each_package_its_state_and_icon() {
        let got = json!({"packages": [
            {"package": "tui", "state": "/s/tui"},
            {"package": "memes", "icon": "face-slightly-smiling"},
            {"package": "odd", "icon": ""},
            {"layer": "home"}
        ]});
        assert_eq!(
            listed(&got),
            [
                PackageEntry {
                    id: "tui".into(),
                    state: Some("/s/tui".into()),
                    icon: None,
                    name: None,
                    group: None,
                    sessions: None,
                },
                PackageEntry {
                    id: "memes".into(),
                    state: None,
                    icon: Some("face-slightly-smiling".into()),
                    name: None,
                    group: None,
                    sessions: None,
                },
                PackageEntry {
                    id: "odd".into(),
                    state: None,
                    icon: None,
                    name: None,
                    group: None,
                    sessions: None,
                },
            ]
        );
    }

    /// 核心 VL-1：声明了 `[connection] sessions` 的包带组名（照连接的语言挑好的），会话列表照它写；没声明的、空的没有。
    #[test]
    fn a_package_that_lists_its_venue_sessions_carries_the_group_name() {
        let got = json!({"packages": [
            {"package": "voice-assistant", "connection": {"platform": "voice", "sessions": "语音助手"}},
            {"package": "chat", "connection": {"platform": "chat"}},
            {"package": "odd", "connection": {"platform": "odd", "sessions": ""}},
        ]});
        let names: Vec<_> = listed(&got).into_iter().map(|p| p.sessions).collect();
        assert_eq!(names, [Some("语音助手".into()), None, None]);
    }

    #[test]
    fn a_package_in_a_group_carries_the_groups_name() {
        // 核心 BS-1下上：回应顶上列组，每一项写它在哪几个组里。
        let got = json!({"groups": [{"id": "basesystem", "name": "基础系统"}], "packages": [
            {"package": "shell", "name": "跑命令", "groups": ["basesystem"]},
            {"package": "odd", "groups": ["lonely"]},
            {"package": "weather"}
        ]});
        let groups: Vec<_> = listed(&got).into_iter().map(|p| p.group).collect();
        assert_eq!(
            groups,
            [
                Some(("basesystem".into(), "基础系统".into())),
                Some(("lonely".into(), "lonely".into())),
                None
            ],
            "顶上没列的组照编号写"
        );
    }

    #[test]
    fn packages_and_mcp_servers_changing_mean_the_tools_changed() {
        let push = |method: &str| json!({"method": method, "params": {}});
        assert!(tools_changed(&push("package.changed")));
        assert!(tools_changed(&push("mcp.changed")));
        assert!(!tools_changed(&push("sessions.changed")));
        assert!(!tools_changed(&push("config.changed")));
    }
}
