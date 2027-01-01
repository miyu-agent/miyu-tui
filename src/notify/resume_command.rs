//! 回到一个会话时敲的那条命令（蓝图 `tui.md`「指定会话启动与 herdr 恢复」）：报给 herdr 的、写给终端的（OSC 7577）用同一条。

/// 恢复命令打头的那几个（2026-11-02 项目主人：herdr 重启以后 Miyu 没回来）：herdr 要「PATH 上的一个命令名，不是路径」。
/// 核心转交 `miyu tui` 来的（`MIYU_PROGRAM` 是核心的路径）照人敲的那个命令写 `<名字> tui`，不然写终端自己的名字；PATH 上找不到
/// 那个名字的不报恢复命令（报了重启时也跑不起来，原来写死 `miyu-tui`，装的是 `miyu`、`miyu-remake` 的都跑不起来）。
/// 直接敲 `miyu` 开的核心不给 `MIYU_PROGRAM`（核心文档 `dev/head.md`），装好的终端在包文件夹里、自己的名字也不在 PATH 上：写
/// `miyu tui`（2027-01-01 在真的 herdr-core 里撞见，最常用的这种开法原来什么都不报）。
pub fn resume_command(var: &impl Fn(&str) -> Option<String>) -> Option<Vec<String>> {
    let path = var("PATH").unwrap_or_default();
    let found = |name: &str| std::env::split_paths(&path).any(|dir| dir.join(name).is_file());
    let core = |name: &str| found(name).then(|| vec![name.to_string(), "tui".to_string()]);
    match var("MIYU_PROGRAM").filter(|p| !p.is_empty()) {
        Some(program) => {
            let name = std::path::Path::new(&program).file_name()?;
            core(&name.to_string_lossy())
        }
        None => {
            let own = env!("CARGO_PKG_NAME");
            if found(own) {
                return Some(vec![own.to_string()]);
            }
            // 指明了核心程序的是开发时自己起的，不是敲 `miyu` 开的。
            var("MIYU_CORE_BIN").is_none().then(|| core(MAIN))?
        }
    }
}

/// 主程序的名字。
const MAIN: &str = if cfg!(windows) { "miyu.exe" } else { "miyu" };

#[cfg(test)]
mod tests {
    use super::resume_command;

    /// 恢复命令照人敲的那个命令名写，PATH 上找不到的不报（2026-11-02 项目主人：herdr 重启以后 Miyu 没回来）。
    #[test]
    fn the_resume_command_is_the_name_the_person_typed_and_must_be_on_path() {
        let dir = std::env::temp_dir().join(format!("miyu-herdr-path-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("miyu-remake"), b"").unwrap();
        std::fs::write(dir.join(env!("CARGO_PKG_NAME")), b"").unwrap();
        let path = dir.to_string_lossy().into_owned();
        let var = |program: Option<&str>| {
            let path = path.clone();
            let program = program.map(str::to_string);
            move |name: &str| match name {
                "PATH" => Some(path.clone()),
                "MIYU_PROGRAM" => program.clone(),
                _ => None,
            }
        };
        assert_eq!(
            resume_command(&var(Some("/home/a/.local/bin/miyu-remake"))),
            Some(vec!["miyu-remake".to_string(), "tui".to_string()]),
            "核心转交来的写核心的名字加 tui"
        );
        assert_eq!(
            resume_command(&var(Some("/opt/x/miyu-other"))),
            None,
            "PATH 上没有的不报"
        );
        assert_eq!(
            resume_command(&var(None)),
            Some(vec![env!("CARGO_PKG_NAME").to_string()]),
            "直接开的写终端自己的名字"
        );
        std::fs::remove_file(dir.join(env!("CARGO_PKG_NAME"))).unwrap();
        assert_eq!(
            resume_command(&var(None)),
            None,
            "自己的名字、主程序都不在 PATH 上"
        );
        std::fs::write(dir.join(super::MAIN), b"").unwrap();
        assert_eq!(
            resume_command(&var(None)),
            Some(vec![super::MAIN.to_string(), "tui".to_string()]),
            "直接敲 miyu 开的"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
