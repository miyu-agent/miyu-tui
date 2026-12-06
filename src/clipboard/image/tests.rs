use std::cell::RefCell;
use std::time::Duration;

use super::{Found, Runner, linux_files, linux_image, mac_png, pictures};

/// 一张小图编成 `format`。
fn encoded(format: image::ImageFormat) -> Vec<u8> {
    let mut out = Vec::new();
    image::RgbImage::from_pixel(2, 2, image::Rgb([10, 200, 90]))
        .write_to(&mut std::io::Cursor::new(&mut out), format)
        .unwrap();
    out
}

/// 假的 `wl-paste`：说它有 `types` 这几种；`data` 里有的那一种读得到，读不到的照 `fails` 先失败几回。记下每回调用。
struct Board {
    types: &'static str,
    data: Vec<(&'static str, Vec<u8>)>,
    fails: RefCell<Vec<(&'static str, usize)>>,
    calls: RefCell<Vec<String>>,
}

impl Board {
    fn new(types: &'static str, data: Vec<(&'static str, Vec<u8>)>) -> Board {
        Board {
            types,
            data,
            fails: RefCell::new(Vec::new()),
            calls: RefCell::new(Vec::new()),
        }
    }

    /// `mime` 那一种头 `times` 回读不到（超时、失败）。
    fn failing(self, mime: &'static str, times: usize) -> Board {
        self.fails.borrow_mut().push((mime, times));
        self
    }
}

impl Runner for Board {
    fn has(&self, cmd: &str) -> bool {
        cmd == "wl-paste"
    }

    fn run(&self, cmd: &str, args: &[&str], _: Duration) -> Option<Vec<u8>> {
        assert_eq!(cmd, "wl-paste");
        let what = args.last().copied().unwrap_or_default();
        self.calls.borrow_mut().push(what.to_string());
        if what == "--list-types" {
            return Some(self.types.as_bytes().to_vec());
        }
        if let Some((_, left)) = self.fails.borrow_mut().iter_mut().find(|(m, _)| *m == what)
            && *left > 0
        {
            *left -= 1;
            return None;
        }
        self.data
            .iter()
            .find(|(m, _)| *m == what)
            .map(|(_, b)| b.clone())
    }
}

/// 假的剪贴板：Wayland 那一侧是字，X11 那一侧卡着一张旧图。
struct Stale;

impl Runner for Stale {
    fn has(&self, cmd: &str) -> bool {
        matches!(cmd, "wl-paste" | "xclip")
    }

    fn run(&self, cmd: &str, args: &[&str], _: Duration) -> Option<Vec<u8>> {
        let out = match (cmd, args.last().copied()) {
            ("wl-paste", Some("--list-types")) => {
                b"text/plain;charset=utf-8\ntext/plain\n".to_vec()
            }
            ("xclip", Some("-o")) if args.contains(&"TARGETS") => b"TARGETS\nimage/png\n".to_vec(),
            ("xclip", Some("-o")) => encoded(image::ImageFormat::Png),
            _ => return None,
        };
        Some(out)
    }
}

#[test]
fn when_wayland_says_text_the_stale_x11_image_is_not_asked() {
    // 2026-10-10 项目主人报：复制了磁力链接，Ctrl+V 还是粘出一张图（X11 那一侧卡着旧图）。
    assert_eq!(
        linux_image(true, &Stale),
        Found::Absent,
        "Wayland 答了是字，就照字"
    );
    assert!(
        matches!(linux_image(false, &Stale), Found::Got(_, "png")),
        "没有 Wayland 的照 X11"
    );
}

#[test]
fn pictures_are_picked_core_kinds_first_then_any_other_image() {
    assert_eq!(
        pictures("image/jpeg\nimage/png\n"),
        ["image/png", "image/jpeg"]
    );
    assert_eq!(pictures("image/webp"), ["image/webp"]);
    assert!(
        pictures("text/plain\nUTF8_STRING\nTARGETS").is_empty(),
        "只有字"
    );
    assert_eq!(
        pictures("image/png\ntext/html"),
        ["image/png"],
        "浏览器复制图片：带一份 HTML，不算字"
    );
    assert_eq!(
        pictures("image/bmp\nimage/tiff\nimage/png\nimage/svg+xml"),
        ["image/png", "image/bmp", "image/tiff"],
        "别的 image/* 排在后面，SVG 是字"
    );
}

#[test]
fn a_clipboard_with_only_a_bitmap_is_taken_as_a_png() {
    // 2026-12-06 主人：fish 里 Ctrl+V 贴只有 image/bmp 的图，图的字节被当字插进了命令行（lite2 实测 SP-1 第 1 节）。
    let board = Board::new(
        "image/bmp\n",
        vec![("image/bmp", encoded(image::ImageFormat::Bmp))],
    );
    let Found::Got(bytes, ext) = linux_image(true, &board) else {
        panic!("只有 BMP 也收");
    };
    assert_eq!(ext, "png");
    assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
    let tiff = Board::new(
        "image/tiff\n",
        vec![("image/tiff", encoded(image::ImageFormat::Tiff))],
    );
    assert!(
        matches!(linux_image(true, &tiff), Found::Got(_, "png")),
        "TIFF 也换成 PNG"
    );
}

#[test]
fn a_read_that_fails_once_is_tried_again() {
    // 同上：image/png 读失败了。读不到的再读一回（等长一点），再不行换下一种。
    let png = encoded(image::ImageFormat::Png);
    let board = Board::new("image/png\n", vec![("image/png", png.clone())]).failing("image/png", 1);
    assert_eq!(linux_image(true, &board), Found::Got(png, "png"));
    assert_eq!(
        *board.calls.borrow(),
        ["--list-types", "image/png", "image/png"]
    );
    let board = Board::new(
        "image/png\nimage/bmp\n",
        vec![("image/bmp", encoded(image::ImageFormat::Bmp))],
    );
    assert!(
        matches!(linux_image(true, &board), Found::Got(_, "png")),
        "PNG 读不到换 BMP"
    );
    assert_eq!(
        *board.calls.borrow(),
        ["--list-types", "image/png", "image/png", "image/bmp"]
    );
}

#[test]
fn a_picture_that_cannot_be_read_at_all_is_failed_not_absent() {
    // 说有图却读不出来、解不开的：调的照它提示一句，不去读字（读字会读出图的原始字节）。
    let board = Board::new("image/png\ntext/plain\n", Vec::new());
    assert_eq!(linux_image(true, &board), Found::Failed);
    let broken = Board::new(
        "image/png\n",
        vec![("image/png", b"\x89PNG broken".to_vec())],
    );
    assert_eq!(linux_image(true, &broken), Found::Failed, "读到了解不开");
    let words = Board::new("text/plain\n", Vec::new());
    assert_eq!(linux_image(true, &words), Found::Absent, "没有图的照字");
}

/// 假的剪贴板：文件管理器里复制的一张图（`text/uri-list`，另附一份图）。
struct Copied;

impl Runner for Copied {
    fn has(&self, cmd: &str) -> bool {
        cmd == "wl-paste"
    }

    fn run(&self, cmd: &str, args: &[&str], _: Duration) -> Option<Vec<u8>> {
        let out: &[u8] = match (cmd, args.last().copied()) {
            ("wl-paste", Some("--list-types")) => b"text/uri-list\ntext/plain\nimage/png\n",
            ("wl-paste", Some("text/uri-list")) => b"file:///tmp/a.png\r\n",
            ("wl-paste", Some("image/png")) => b"\x89PNG",
            _ => return None,
        };
        Some(out.to_vec())
    }
}

#[test]
fn ctrl_v_takes_copied_files_then_pictures_then_text() {
    // 2026-10-10 项目主人：「ctrl+shift+V 粘贴文字，ctrl+V 粘贴占位符」。附了字的图照图（原来 10-09 定的是有字照字，
    // 那一回粘出图的根子是 X11 那一侧卡着旧图，上一个测试守着）。
    assert_eq!(
        pictures("text/plain;charset=utf-8\ntext/plain\nimage/png"),
        ["image/png"],
        "附了字也照图"
    );
    assert!(
        pictures("text/uri-list\nimage/png").is_empty(),
        "复制的是文件：照文件收"
    );
    assert_eq!(
        linux_files(true, &Copied).as_deref(),
        Some("file:///tmp/a.png")
    );
    assert_eq!(linux_image(true, &Copied), Found::Absent);
    assert_eq!(linux_files(true, &Stale), None, "只有字的不是文件");
}

#[test]
fn the_mac_clipboard_hex_turns_into_bytes() {
    assert_eq!(
        mac_png("«data PNGf89504E47»\n"),
        Some(vec![0x89, 0x50, 0x4e, 0x47])
    );
    assert_eq!(mac_png("你好"), None, "剪贴板里是字");
    assert_eq!(mac_png("«data PNGf8950Z»"), None, "不是十六进制");
}
