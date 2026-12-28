//! 认 Miyu.app（蓝图 `tui.md`「系统通知」第 9 条）：`Contents/Info.plist` 里有 `MiyuNotify`、值是整数 1 的才会弹通知。没有这个键的
//! 老版本绝不能叫：它不认识 `--notify`，当成平常启动，会打开浏览器。

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

/// `Info.plist` 最多读这么大；更大的当不支持。
const PLIST_MAX: u64 = 256 * 1024;

/// 照先后去哪找：自己的可执行文件所在的应用包（链接解开前后都看，套着的从里往外），`/Applications`，家目录的 `Applications`。
pub fn places(exe: Option<&Path>, home: Option<&Path>) -> Vec<PathBuf> {
    let mut apps: Vec<PathBuf> = Vec::new();
    let real = exe.and_then(|exe| std::fs::canonicalize(exe).ok());
    for exe in exe.into_iter().chain(real.as_deref()) {
        apps.extend(
            exe.ancestors()
                .skip(1)
                .filter(|dir| {
                    dir.extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case("app"))
                })
                .map(Path::to_path_buf),
        );
    }
    apps.push("/Applications/Miyu.app".into());
    apps.extend(home.map(|home| home.join("Applications").join("Miyu.app")));
    apps
}

/// 第一个会弹通知的应用包里的程序；都没有的是 `None`。
pub fn find(apps: &[PathBuf]) -> Option<PathBuf> {
    apps.iter().find_map(|app| {
        let contents = app.join("Contents");
        let program = contents.join("MacOS").join("miyu-applet");
        (supports(&contents.join("Info.plist")) && program.is_file()).then_some(program)
    })
}

/// 这份 `Info.plist` 写了会弹通知。读不出来、太大、不是文字（二进制的 plist）的都当没写。
fn supports(plist: &Path) -> bool {
    // 先看是不是普通文件：管道这类一打开就会卡住。
    if !plist.is_file() {
        return false;
    }
    let mut text = String::new();
    let read = File::open(plist)
        .and_then(|file| file.take(PLIST_MAX + 1).read_to_string(&mut text))
        .is_ok_and(|read| read as u64 <= PLIST_MAX);
    read && declares(&text)
}

/// XML 的 plist 里有 `<key>MiyuNotify</key>`，紧跟着的值是 `<integer>1</integer>`；注释掉的不算。
fn declares(text: &str) -> bool {
    let text = uncommented(text);
    text.split("<key>").skip(1).any(|entry| {
        let Some((key, value)) = entry.split_once("</key>") else {
            return false;
        };
        key.trim() == "MiyuNotify"
            && value
                .trim_start()
                .strip_prefix("<integer>")
                .and_then(|v| v.split_once("</integer>"))
                .is_some_and(|(v, _)| v.trim() == "1")
    })
}

/// 去掉 XML 的注释；没收尾的注释后面全不要。
fn uncommented(mut text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    while let Some((before, comment)) = text.split_once("<!--") {
        out.push_str(before);
        text = comment.split_once("-->").map_or("", |(_, after)| after);
    }
    out.push_str(text);
    out
}

#[cfg(test)]
mod tests {
    use super::{PLIST_MAX, declares, places, supports};
    use std::path::{Path, PathBuf};

    #[test]
    fn only_the_key_with_the_integer_one_counts() {
        let plist = |inside: &str| format!("<plist version=\"1.0\"><dict>{inside}</dict></plist>");
        let yes = [
            "<key>MiyuNotify</key><integer>1</integer>",
            "<key>CFBundleName</key>\n\t<string>Miyu</string>\n\t<key>MiyuNotify</key>\n\t<integer>1</integer>\n",
            "<!-- 说明 --><key>MiyuNotify</key><!-- 一 --><integer>1</integer>",
        ];
        for inside in yes {
            assert!(declares(&plist(inside)), "{inside}");
        }
        let no = [
            "",
            "<key>CFBundleName</key><string>Miyu</string>",
            "<key>MiyuNotify</key><integer>0</integer>",
            "<key>MiyuNotify</key><integer>10</integer>",
            "<key>MiyuNotify</key><string>1</string>",
            "<key>MiyuNotify</key><true/>",
            "<key>MiyuNotifyLater</key><integer>1</integer>",
            "<key>MiyuNotify</key><string>x</string><key>Other</key><integer>1</integer>",
            "<string>MiyuNotify</string><integer>1</integer>",
            "<!-- <key>MiyuNotify</key><integer>1</integer> -->",
            "<!-- <key>MiyuNotify</key><integer>1</integer>",
            "<key>MiyuNotify</key><integer>1",
            "<key>MiyuNotify",
        ];
        for inside in no {
            assert!(!declares(&plist(inside)), "{inside}");
        }
    }

    #[test]
    fn a_missing_binary_or_huge_plist_is_not_supported() {
        let dir = std::env::temp_dir().join(format!("miyu-plist-{}", std::process::id()));
        drop(std::fs::remove_dir_all(&dir));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("Info.plist");
        assert!(!supports(&file), "没有这个文件");
        assert!(!supports(&dir), "是个目录");
        let good = "<key>MiyuNotify</key><integer>1</integer>";
        std::fs::write(&file, good).unwrap();
        assert!(supports(&file));
        std::fs::write(&file, b"bplist00\xd1\x01\x02ZMiyuNotify\x10\x01\xff").unwrap();
        assert!(!supports(&file), "二进制的");
        let pad = " ".repeat(PLIST_MAX as usize - good.len());
        std::fs::write(&file, format!("{good}{pad}")).unwrap();
        assert!(supports(&file), "刚好到上限");
        std::fs::write(&file, format!("{good}{pad} ")).unwrap();
        assert!(!supports(&file), "过了上限");
        drop(std::fs::remove_dir_all(&dir));
    }

    #[test]
    fn its_own_bundle_comes_first() {
        let exe = Path::new("/nowhere/Miyu.app/Contents/Resources/tui/bin/miyu-tui");
        let apps = places(Some(exe), Some(Path::new("/nowhere/home")));
        let want = [
            "/nowhere/Miyu.app",
            "/Applications/Miyu.app",
            "/nowhere/home/Applications/Miyu.app",
        ];
        assert_eq!(apps, want.map(PathBuf::from));
        assert_eq!(
            places(None, None),
            [PathBuf::from("/Applications/Miyu.app")]
        );
    }
}
