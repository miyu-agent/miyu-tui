//! Windows 剪贴板里的位图换成 PNG（核心只收 PNG、JPEG、GIF、WebP）：截图（`PrintScreen`、`Win+Shift+S`）多半只放位图
//! （`CF_DIB`、`CF_DIBV5`），读出来是一份 BMP。在进程里解开、存成 PNG，压得快一点，不起 PowerShell（`windows.rs`）。
//! 平台无关，哪个平台都编、都测。

use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{DynamicImage, ImageEncoder, ImageFormat};

/// 一份 BMP 换成 PNG；解不开、存不成的是 `None`。32 位的位图里透明度一律是 0 的（不少程序放进剪贴板的截图就是这样，
/// 那一个字节当填充）当不透明，不然贴出来是一张全透明的图。
pub(super) fn to_png(bmp: &[u8]) -> Option<Vec<u8>> {
    let image = image::load_from_memory_with_format(bmp, ImageFormat::Bmp).ok()?;
    let image = match image {
        DynamicImage::ImageRgba8(mut rgba) => {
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
    use super::to_png;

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
    }
}
