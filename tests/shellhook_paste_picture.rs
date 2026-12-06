//! shell 里 `Ctrl+V` 贴图（2026-12-06 主人：fish 里剪贴板只有 `image/bmp`、或者 `image/png` 读失败时，`shellhook paste` 退出码
//! 是 1，脚本退回 fish 自己的粘贴，图的字节被当字插进命令行，「应该让它粘贴上」）：真跑 `shellhook paste`，剪贴板换成假的
//! `wl-paste`（照测试目录里的几个文件答），看交回什么、退出码几、存下的是不是 PNG。只在 Linux 上跑（macOS、Windows 在进程里
//! 问系统，测试里不碰）。
#![cfg(target_os = "linux")]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// 假的 `wl-paste`：`--list-types` 印 `types`（没有这个文件的当失败）；`--type <种>` 印 `data/<种里的 / 换成 _>`，`fail/<同>`
/// 里写着几就先失败几回；不带类型的（读字）印 `plain`。每回调用记进 `calls`。
const WL_PASTE: &str = r#"#!/bin/sh
dir=@DIR@
printf '%s\n' "$*" >> "$dir/calls"
case $1 in
    --list-types) [ -e "$dir/types" ] && exec cat "$dir/types"; exit 1 ;;
    --type)
        name=$(printf '%s' "$2" | tr / _)
        if [ -e "$dir/fail/$name" ]; then
            left=$(cat "$dir/fail/$name")
            if [ "$left" -gt 0 ]; then
                echo $((left - 1)) > "$dir/fail/$name"
                exit 1
            fi
        fi
        [ -e "$dir/data/$name" ] && exec cat "$dir/data/$name"
        exit 1 ;;
    *) [ -e "$dir/plain" ] && exec cat "$dir/plain"; exit 1 ;;
esac
"#;

/// 一个测试一个临时目录：`bin/` 放假的 `wl-paste`，`board/` 是它照着答的那几个文件，`cache/` 是缓存目录。
struct Sandbox(PathBuf);

impl Sandbox {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("miyu-paste-{name}-{}", std::process::id()));
        drop(fs::remove_dir_all(&root));
        for dir in ["bin", "board/data", "board/fail", "cache", "home"] {
            fs::create_dir_all(root.join(dir)).expect("临时目录里读写得了");
        }
        let root = fs::canonicalize(&root).expect("在");
        let program = root.join("bin/wl-paste");
        let board = root.join("board");
        fs::write(
            &program,
            WL_PASTE.replace("@DIR@", &format!("'{}'", board.display())),
        )
        .expect("写得进");
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).expect("可执行");
        // X11 那两个也放假的（一律读不到）：测试只许拉起测试目录里的剪贴板命令（`MIYU_TUI_FAKES`），机器上装着真的也不碰。
        for other in ["xclip", "xsel"] {
            let file = root.join("bin").join(other);
            fs::write(&file, "#!/bin/sh\nexit 1\n").expect("写得进");
            fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).expect("可执行");
        }
        Self(root)
    }

    fn board(&self, name: &str, bytes: &[u8]) {
        fs::write(self.0.join("board").join(name), bytes).expect("写得进");
    }

    /// 剪贴板里 `mime` 那一种是 `bytes`。
    fn data(&self, mime: &str, bytes: &[u8]) {
        self.board(&format!("data/{}", mime.replace('/', "_")), bytes);
    }

    /// 读 `mime` 那一种头 `times` 回失败。
    fn fail(&self, mime: &str, times: u32) {
        self.board(
            &format!("fail/{}", mime.replace('/', "_")),
            times.to_string().as_bytes(),
        );
    }

    fn calls(&self) -> Vec<String> {
        fs::read_to_string(self.0.join("board/calls"))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// 跑 `miyu-tui shellhook paste`：交回退出码、标准输出。
    fn paste(&self) -> (Option<i32>, String) {
        let path = format!("{}:/usr/bin:/bin", self.0.join("bin").display());
        let out = Command::new(env!("CARGO_BIN_EXE_miyu-tui"))
            .args(["shellhook", "paste", "--shell-pid", "424242"])
            .env("HOME", self.0.join("home"))
            .env("XDG_CACHE_HOME", self.0.join("cache"))
            .env("XDG_CONFIG_HOME", self.0.join("home/.config"))
            .env("MIYU_HOME", self.0.join("miyu-home"))
            .env("MIYU_TUI_FAKES", self.0.join("bin"))
            .env("WAYLAND_DISPLAY", "wayland-test")
            .env("PATH", path)
            .env("LANG", "zh_CN.UTF-8")
            .env_remove("LC_ALL")
            .env_remove("LC_MESSAGES")
            .env_remove("DISPLAY")
            .stdin(Stdio::null())
            .output()
            .expect("起得来 miyu-tui");
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
        )
    }

    /// 存下的图（缓存目录里，`tui/pasted/<shell>/` 下）。
    fn saved(&self) -> Vec<PathBuf> {
        fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
            for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(&path, out);
                } else if path.components().any(|c| c.as_os_str() == "pasted") {
                    out.push(path);
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.0.join("cache"), &mut out);
        out
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.0));
    }
}

fn encoded(format: image::ImageFormat) -> Vec<u8> {
    let mut out = Vec::new();
    image::RgbImage::from_pixel(4, 3, image::Rgb([30, 140, 220]))
        .write_to(&mut std::io::Cursor::new(&mut out), format)
        .expect("编得成");
    out
}

/// 存下的只有一张，是 PNG。
fn one_png(sandbox: &Sandbox) {
    let saved = sandbox.saved();
    assert_eq!(saved.len(), 1, "{saved:?}");
    assert_eq!(saved[0].extension().and_then(|e| e.to_str()), Some("png"));
    let bytes = fs::read(&saved[0]).expect("读得到");
    assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"), "存的是 PNG");
}

#[test]
fn a_clipboard_with_only_a_bitmap_pastes_as_a_picture() {
    let sandbox = Sandbox::new("bmp");
    sandbox.board("types", b"image/bmp\n");
    sandbox.data("image/bmp", &encoded(image::ImageFormat::Bmp));
    assert_eq!(sandbox.paste(), (Some(0), "[图片 1]".to_string()));
    one_png(&sandbox);
}

#[test]
fn a_png_read_that_fails_is_read_again() {
    let sandbox = Sandbox::new("retry");
    sandbox.board("types", b"image/png\ntext/plain\n");
    sandbox.data("image/png", &encoded(image::ImageFormat::Png));
    sandbox.fail("image/png", 1);
    assert_eq!(sandbox.paste(), (Some(0), "[图片 1]".to_string()));
    one_png(&sandbox);
    let reads = sandbox
        .calls()
        .iter()
        .filter(|c| c.as_str() == "--type image/png")
        .count();
    assert_eq!(reads, 2, "{:?}", sandbox.calls());
}

#[test]
fn a_picture_that_cannot_be_read_says_why_and_inserts_nothing() {
    // 说有 PNG、怎么读都读不到，读字那条路印出来的是图的字节：退出码 3，标准输出上是原因，一个图的字节都不交。
    let sandbox = Sandbox::new("fail");
    sandbox.board("types", b"image/png\n");
    sandbox.fail("image/png", 9);
    sandbox.board("plain", b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR");
    let (code, out) = sandbox.paste();
    assert_eq!(code, Some(3));
    assert_eq!(out, "剪贴板里的图片读取失败，未粘贴");
    assert!(sandbox.saved().is_empty());
}

#[test]
fn when_the_kinds_cannot_be_listed_picture_bytes_from_the_text_read_are_still_a_picture() {
    // 剪贴板没说清有哪几种（`--list-types` 失败）：读字读出来的是一张图，照图收；认不出的字节也不当字交回去。
    let sandbox = Sandbox::new("unlisted");
    sandbox.board("plain", &encoded(image::ImageFormat::Png));
    assert_eq!(sandbox.paste(), (Some(0), "[图片 1]".to_string()));
    one_png(&sandbox);
    let garbage = Sandbox::new("garbage");
    garbage.board("plain", b"\xff\xfe\x00binary");
    let (code, out) = garbage.paste();
    assert_eq!(code, Some(3), "{out}");
    assert!(!out.contains("binary"));
}

#[test]
fn plain_words_still_paste_as_words() {
    let sandbox = Sandbox::new("words");
    sandbox.board("types", b"text/plain\n");
    sandbox.board("plain", b"echo hi");
    assert_eq!(sandbox.paste(), (Some(0), "echo hi".to_string()));
    let empty = Sandbox::new("empty");
    empty.board("types", b"text/plain\n");
    empty.board("plain", b"");
    assert_eq!(empty.paste().0, Some(1), "空的照旧是 1");
}
