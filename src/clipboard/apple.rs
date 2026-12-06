//! macOS 剪贴板里有什么、取哪一样（蓝图 `tui.md`「输入框」第 12 条「从哪来」）：照 `NSPasteboard` 说它有的几种（UTI）挑。
//! 真去问的在 `mac_board.rs`（只在 macOS 上编）；挑的规矩放在这里，哪个平台都编、都测。
//!
//! 2026-12-02 主人在 Mac 上报 `Ctrl+V` 贴截图要隔好一会儿才出来：原来起三次 `osascript`（问复制的文件一次、`clipboard info`
//! 一次、取图一次），取图那一次 AppleScript 把整张 PNG 印成十六进制（几 MB 的截图印出十几 MB 的字），这边再转回字节。
//! 现在进程里直接要 `public.png` 的原始字节，不起程序、不转格式。

/// 复制的文件（「访达」里复制的）。
pub(super) const FILE_URL: &str = "public.file-url";

/// 认的几种图（UTI），先后是挑的先后：核心直接收的四种，再是读来换成 PNG 的 BMP、TIFF（`bitmap.rs`，2026-12-06 主人：shell 里
/// `Ctrl+V` 贴这种图「应该让它粘贴上」）。截图放进剪贴板的是 `public.png`。扩展名照字节认（`bitmap::usable`）。
const KINDS: [&str; 6] = [
    "public.png",
    "public.jpeg",
    "com.compuserve.gif",
    "org.webmproject.webp",
    "com.microsoft.bmp",
    TIFF,
];

/// TIFF（有的程序复制图片只放这一种）：进程里换不成 PNG 的，换一种读法，起一次 `osascript` 要 PNG（`image.rs`）。
pub(super) const TIFF: &str = "public.tiff";

/// 问剪贴板（测试里换成假的）。
pub(super) trait Board {
    /// 剪贴板说它有的几种（UTI）。
    fn types(&self) -> Vec<String>;
    /// 一种的原始字节。
    fn data(&self, kind: &str) -> Option<Vec<u8>>;
    /// 复制的文件，一个一个的 `file://` 网址。
    fn file_urls(&self) -> Vec<String>;
}

/// 剪贴板里是复制的文件：交回路径，一行一个；不是的交回 `None`。
pub(super) fn files(board: &dyn Board) -> Option<String> {
    if !board.types().iter().any(|t| t == FILE_URL) {
        return None;
    }
    let paths: Vec<String> = board
        .file_urls()
        .iter()
        .filter_map(|url| path_of(url))
        .collect();
    (!paths.is_empty()).then(|| paths.join("\n"))
}

/// 剪贴板里的图。
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Picture {
    /// 核心收的字节和扩展名（BMP、TIFF 已经换成了 PNG）。
    Got(Vec<u8>, &'static str),
    /// 有 TIFF、进程里没读成：由调用的照 `osascript` 那条路要 PNG。
    Tiff,
    /// 说有图，都读不出来、解不开。
    Failed,
    /// 没有图，或者复制的是文件（「访达」复制文件时另附一张图标，不当图）。
    Nothing,
}

/// 剪贴板里的图（[`Picture`]）。
pub(super) fn image(board: &dyn Board) -> Picture {
    let types = board.types();
    let has = |kind: &str| types.iter().any(|t| t == kind);
    if has(FILE_URL) {
        return Picture::Nothing;
    }
    let offered: Vec<&str> = KINDS.into_iter().filter(|k| has(k)).collect();
    if let Some((bytes, ext)) = offered
        .iter()
        .filter_map(|kind| board.data(kind).filter(|b| !b.is_empty()))
        .find_map(super::bitmap::usable)
    {
        return Picture::Got(bytes, ext);
    }
    if has(TIFF) {
        Picture::Tiff
    } else if offered.is_empty() {
        Picture::Nothing
    } else {
        Picture::Failed
    }
}

/// `file:///Users/a/%E5%9B%BE.png` 换成 `/Users/a/图.png`；不是本机文件的网址是 `None`。
fn path_of(url: &str) -> Option<String> {
    let rest = url.strip_prefix("file://")?;
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    let path = crate::input::unescape(rest)?;
    // 「访达」给的目录网址末尾带 `/`。
    let path = path
        .strip_suffix('/')
        .filter(|p| !p.is_empty())
        .unwrap_or(&path);
    path.starts_with('/').then(|| path.to_string())
}

#[cfg(test)]
mod tests {
    use super::{Board, Picture, files, image};

    /// 假的剪贴板：说它有的几种、每种的字节、复制的文件。
    struct Fake(Vec<(&'static str, Vec<u8>)>, Vec<&'static str>);

    impl Board for Fake {
        fn types(&self) -> Vec<String> {
            self.0.iter().map(|(t, _)| (*t).to_string()).collect()
        }

        fn data(&self, kind: &str) -> Option<Vec<u8>> {
            self.0
                .iter()
                .find(|(t, _)| *t == kind)
                .map(|(_, b)| b.clone())
        }

        fn file_urls(&self) -> Vec<String> {
            self.1.iter().map(|u| (*u).to_string()).collect()
        }
    }

    fn encoded(format: image::ImageFormat) -> Vec<u8> {
        let mut out = Vec::new();
        image::RgbImage::from_pixel(2, 2, image::Rgb([10, 200, 90]))
            .write_to(&mut std::io::Cursor::new(&mut out), format)
            .unwrap();
        out
    }

    #[test]
    fn a_screenshot_is_taken_as_png_bytes_without_conversion() {
        let png = encoded(image::ImageFormat::Png);
        let shot = Fake(
            vec![
                ("public.tiff", b"II*\0".to_vec()),
                ("public.png", png.clone()),
            ],
            Vec::new(),
        );
        assert_eq!(image(&shot), Picture::Got(png, "png"));
        assert_eq!(files(&shot), None);
        let jpeg = encoded(image::ImageFormat::Jpeg);
        let copied = Fake(vec![("public.jpeg", jpeg.clone())], Vec::new());
        assert_eq!(image(&copied), Picture::Got(jpeg, "jpg"));
        let words = Fake(vec![("public.utf8-plain-text", b"hi".to_vec())], Vec::new());
        assert_eq!(image(&words), Picture::Nothing);
    }

    #[test]
    fn bmp_and_tiff_turn_into_png_and_an_unreadable_picture_is_failed() {
        // 2026-12-06 主人：贴只有 BMP、TIFF 的图「应该让它粘贴上」。
        for (kind, format) in [
            ("com.microsoft.bmp", image::ImageFormat::Bmp),
            ("public.tiff", image::ImageFormat::Tiff),
        ] {
            let only = Fake(vec![(kind, encoded(format))], Vec::new());
            assert!(
                matches!(image(&only), Picture::Got(ref b, "png") if b.starts_with(b"\x89PNG")),
                "{kind}"
            );
        }
        let tiff = Fake(vec![("public.tiff", b"II*\0".to_vec())], Vec::new());
        assert_eq!(
            image(&tiff),
            Picture::Tiff,
            "TIFF 进程里解不开：照 osascript 那条路取"
        );
        let broken = Fake(vec![("public.png", b"\x89PNG broken".to_vec())], Vec::new());
        assert_eq!(image(&broken), Picture::Failed, "说有图却解不开");
    }

    #[test]
    fn copied_files_come_back_as_paths_and_their_icon_is_not_a_picture() {
        let copied = Fake(
            vec![
                ("public.file-url", Vec::new()),
                ("public.png", encoded(image::ImageFormat::Png)),
            ],
            vec![
                "file:///Users/alice/%E6%99%9A%E9%9C%9E.png",
                "file:///Users/alice/%E6%8A%A5%E5%91%8A%201.pdf",
                "file:///Users/alice/%E5%9B%BE/",
            ],
        );
        assert_eq!(
            files(&copied).as_deref(),
            Some("/Users/alice/晚霞.png\n/Users/alice/报告 1.pdf\n/Users/alice/图")
        );
        assert_eq!(image(&copied), Picture::Nothing, "访达附的图标不当图");
        let remote = Fake(
            vec![("public.file-url", Vec::new())],
            vec!["https://a.com/x"],
        );
        assert_eq!(files(&remote), None);
    }
}
