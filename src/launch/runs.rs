//! 打开就会运行的文件（蓝图 `tui.md`「文件修改」第 2a 条）：「文件修改」那一页不直接开它们，改成在文件夹里选中。名单和网页软件的
//! 同一份规矩（2026-12-23）。

use std::path::Path;

/// Windows：照扩展名认，另加 `PATHEXT` 里的。
#[cfg_attr(not(windows), allow(dead_code))]
pub(super) const WINDOWS: &str = "exe com bat cmd ps1 psm1 vbs vbe js jse wsf wsh msi msix appx scr \
    pif cpl hta lnk url reg jar msc chm inf scf py pyw rb pl sh application appref-ms \
    settingcontent-ms search-ms library-ms";
/// macOS：照扩展名认，另加有执行位的普通文件。
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(super) const MAC: &str =
    "command tool terminal workflow pkg mpkg app jar webloc inetloc fileloc action";
/// Linux：照扩展名认，另加 ELF 程序。
#[cfg_attr(any(windows, target_os = "macos"), allow(dead_code))]
pub(super) const LINUX: &str = "desktop appimage run jar";

/// 打开 `path` 会不会直接运行它：链接连它指向的真实文件一起看，有一个是就算。会读文件，在后台线程里问。
pub(super) fn runs(path: &Path) -> bool {
    let real = path.canonicalize().ok();
    named(path) || real.as_deref().is_some_and(named) || runnable(path)
}

/// 名字的扩展名在不在这个系统的名单里。
fn named(path: &Path) -> bool {
    let name = path.file_name().map(|n| n.to_string_lossy());
    let name = name.as_deref().unwrap_or_default();
    #[cfg(windows)]
    {
        let more = std::env::var("PATHEXT").unwrap_or_default();
        listed(windows_name(name), WINDOWS) || listed(windows_name(name), &more.replace(';', " "))
    }
    #[cfg(target_os = "macos")]
    {
        listed(name, MAC)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        listed(name, LINUX)
    }
}

/// `name` 的扩展名在不在名单里：不分大小写，名单一个空格一个（带不带点都认）。
pub(super) fn listed(name: &str, list: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, ext)| {
        list.split_whitespace()
            .any(|one| one.trim_start_matches('.').eq_ignore_ascii_case(ext))
    })
}

/// Windows 真正认的名字：`:` 后面的备用数据流不算，末尾的点、空格系统自己去掉（`a.exe.` 开的是 `a.exe`）。
#[cfg_attr(not(windows), allow(dead_code))]
pub(super) fn windows_name(name: &str) -> &str {
    let base = name.split_once(':').map_or(name, |(base, _)| base);
    base.trim_end_matches(['.', ' '])
}

/// macOS：有执行位的普通文件（`open` 交给「终端」跑）。
#[cfg(target_os = "macos")]
fn runnable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.metadata()
        .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// Linux：ELF 程序，照开头四个字节认。
#[cfg(all(unix, not(target_os = "macos")))]
fn runnable(path: &Path) -> bool {
    use std::io::Read;
    // 只读普通文件：管道、设备一读就卡住。
    if !path.is_file() {
        return false;
    }
    let mut head = [0u8; 4];
    std::fs::File::open(path)
        .and_then(|mut f| f.read_exact(&mut head))
        .is_ok_and(|()| head == *b"\x7fELF")
}

#[cfg(windows)]
fn runnable(_: &Path) -> bool {
    false
}
