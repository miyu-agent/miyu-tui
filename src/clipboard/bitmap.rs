//! 剪贴板里核心不直接收的图换成 PNG（核心只收 PNG、JPEG、GIF、WebP）：Windows 截图（`PrintScreen`、`Win+Shift+S`）多半只放
//! 位图（`CF_DIB`、`CF_DIBV5`），读出来是一份 BMP（`windows.rs`）；Linux、macOS 上有的程序只放 BMP、TIFF（2026-12-06 主人：
//! shell 里 `Ctrl+V` 贴这种图「应该让它粘贴上」，`image.rs`）。在进程里解开、存成 PNG，压得快一点。平台无关，哪个平台都编、都测。

use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{DynamicImage, ImageEncoder, ImageFormat};

/// 核心直接收的几种：原样交，不转。
const AS_IS: [(ImageFormat, &str); 4] = [
    (ImageFormat::Png, "png"),
    (ImageFormat::Jpeg, "jpg"),
    (ImageFormat::Gif, "gif"),
    (ImageFormat::WebP, "webp"),
];

/// 从剪贴板读来的一份图：照字节认是哪种（不信剪贴板说的类型），核心直接收的原样交回、带扩展名，别的换成 PNG；认不出、
/// 解不开的是 `None`。原样交的只读图头（宽高）看是不是图，不整张解开：贴大截图不多等。
pub(super) fn usable(bytes: Vec<u8>) -> Option<(Vec<u8>, &'static str)> {
    let format = image::guess_format(&bytes).ok()?;
    if let Some((_, ext)) = AS_IS.iter().find(|(f, _)| *f == format) {
        image::ImageReader::with_format(std::io::Cursor::new(&bytes), format)
            .into_dimensions()
            .ok()?;
        return Some((bytes, ext));
    }
    to_png(&bytes).map(|png| (png, "png"))
}

/// 一份图（BMP、TIFF 这些，照字节认）换成 PNG；解不开、存不成的是 `None`。32 位的位图里透明度一律是 0 的（不少程序放进
/// 剪贴板的截图就是这样，那一个字节当填充）当不透明，不然贴出来是一张全透明的图。
pub(super) fn to_png(bytes: &[u8]) -> Option<Vec<u8>> {
    let bmp = image::guess_format(bytes).ok()? == ImageFormat::Bmp;
    let image = image::load_from_memory(bytes).ok()?;
    let image = match image {
        DynamicImage::ImageRgba8(mut rgba) if bmp => {
            if rgba.pixels().all(|p| p[3] == 0) {
                rgba.pixels_mut().for_each(|p| p[3] = u8::MAX);
            }
            DynamicImage::ImageRgba8(rgba)
        }
        other => other,
    };
    let mut out = Vec::new();
    PngEncoder::new_with_quality(&mut out, CompressionType::Fast, FilterType::Adaptive)
        .write_image(
            image.as_bytes(),
            image.width(),
            image.height(),
            image.color().into(),
        )
        .ok()?;
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::{to_png, usable};

    /// 一份 32 位、带透明度掩码的 BMP（`BITMAPV5HEADER`，同 `CF_DIBV5`），自下而上：`pixels` 照从上到下、从左到右给
    /// （B、G、R、A）。
    fn bmp_v5(width: u32, height: u32, pixels: &[[u8; 4]]) -> Vec<u8> {
        let data: Vec<u8> = pixels
            .chunks(width as usize)
            .rev()
            .flatten()
            .flatten()
            .copied()
            .collect();
        let offset = 14 + 124;
        let mut out = Vec::new();
        out.extend(b"BM");
        out.extend((offset + data.len() as u32).to_le_bytes());
        out.extend([0u8; 4]);
        out.extend(offset.to_le_bytes());
        out.extend(124u32.to_le_bytes());
        out.extend(width.to_le_bytes());
        out.extend(height.to_le_bytes());
        out.extend(1u16.to_le_bytes());
        out.extend(32u16.to_le_bytes());
        out.extend(3u32.to_le_bytes()); // BI_BITFIELDS
        out.extend((data.len() as u32).to_le_bytes());
        out.extend([0u8; 16]); // 分辨率、调色板
        for mask in [0x00FF_0000u32, 0x0000_FF00, 0x0000_00FF, 0xFF00_0000] {
            out.extend(mask.to_le_bytes());
        }
        out.extend(0x7352_4742u32.to_le_bytes()); // 'sRGB'
        out.extend([0u8; 36 + 12 + 16]); // 端点、伽马、意图、配置文件、保留
        out.extend(data);
        out
    }

    fn decoded(png: &[u8]) -> image::RgbaImage {
        image::load_from_memory_with_format(png, image::ImageFormat::Png)
            .unwrap()
            .to_rgba8()
    }

    #[test]
    fn a_screenshot_bitmap_with_zero_alpha_turns_into_an_opaque_png() {
        // 红、绿 / 蓝、白，透明度都是 0（截图常见的样子）。
        let bmp = bmp_v5(
            2,
            2,
            &[
                [0, 0, 255, 0],
                [0, 255, 0, 0],
                [255, 0, 0, 0],
                [255, 255, 255, 0],
            ],
        );
        let png = to_png(&bmp).unwrap();
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
        let image = decoded(&png);
        assert_eq!(image.dimensions(), (2, 2));
        assert_eq!(
            image.get_pixel(0, 0).0,
            [255, 0, 0, 255],
            "左上是红的，不透明"
        );
        assert_eq!(image.get_pixel(1, 0).0, [0, 255, 0, 255]);
        assert_eq!(image.get_pixel(0, 1).0, [0, 0, 255, 255]);
        assert_eq!(image.get_pixel(1, 1).0, [255, 255, 255, 255]);
    }

    #[test]
    fn real_transparency_is_kept() {
        let bmp = bmp_v5(2, 1, &[[0, 0, 255, 255], [0, 0, 0, 0]]);
        let image = decoded(&to_png(&bmp).unwrap());
        assert_eq!(image.get_pixel(0, 0).0, [255, 0, 0, 255]);
        assert_eq!(
            image.get_pixel(1, 0).0[3],
            0,
            "有不透明的像素：透明的照旧透明"
        );
    }

    #[test]
    fn what_is_not_a_bitmap_is_none() {
        assert_eq!(to_png(b"not a bitmap"), None);
        assert_eq!(usable(b"not a picture".to_vec()), None);
        let png = encoded(image::ImageFormat::Png);
        assert_eq!(
            usable(png[..20].to_vec()),
            None,
            "PNG 只剩个开头：图头读不出来"
        );
    }

    fn encoded(format: image::ImageFormat) -> Vec<u8> {
        let mut out = Vec::new();
        image::RgbImage::from_pixel(3, 2, image::Rgb([200, 30, 60]))
            .write_to(&mut std::io::Cursor::new(&mut out), format)
            .unwrap();
        out
    }

    #[test]
    fn what_the_core_takes_stays_as_is_and_bmp_or_tiff_turn_into_png() {
        // 2026-12-06 主人：shell 里 Ctrl+V 贴只有 image/bmp 的图「应该让它粘贴上」。
        let png = encoded(image::ImageFormat::Png);
        assert_eq!(usable(png.clone()), Some((png, "png")), "PNG 原样");
        let jpeg = encoded(image::ImageFormat::Jpeg);
        assert_eq!(usable(jpeg.clone()), Some((jpeg, "jpg")), "JPEG 原样");
        for format in [image::ImageFormat::Bmp, image::ImageFormat::Tiff] {
            let (bytes, ext) = usable(encoded(format)).unwrap();
            assert_eq!(ext, "png", "{format:?} 换成 PNG");
            assert_eq!(decoded(&bytes).get_pixel(2, 1).0, [200, 30, 60, 255]);
        }
    }
}
