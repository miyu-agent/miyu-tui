//! SVG 栅格化（蓝图 `tui.md`「图片、公式和 mermaid 图」第 4、9 条）：照 SVG 的自然大小算格子，一次渲到那个尺寸，
//! 底透明。mermaid 出的 SVG、回答里写的 `<svg>` 都走这里。
//!
//! 回答里写的 `<svg>` 不引用外面的东西：`<image>` 只画 `data:` 开头内嵌的 SVG，本机文件、网址都不读；
//! 位图不画（没开 resvg 的位图解码）。
//!
//! 画以前挡两样画不了的（2026-11-28 审计第三批）：套得太深的（`depth.rs`，MT-43：撑爆出图线程的栈），要的画布太大的
//! （`budget.rs`，MT-36：申请不下来）。两样都是 abort、接不住，只能在进去以前挡。

mod budget;
mod depth;

use std::sync::{Arc, OnceLock};

use image::RgbaImage;
use resvg::tiny_skia;
use resvg::usvg::{self, ImageHrefResolver, fontdb};

use super::cells::{self, Cell, Fit};

/// 回答里写的 `<svg>`：照它自己的颜色画，不读外面的东西。`fonts` 是中文字体，照先后找。
///
/// # Errors
///
/// SVG 读不懂、套得太深、要的画布太大、尺寸是 0 时返回原因。
pub fn draw(
    source: &str,
    fonts: &[String],
    cell: Cell,
    max_cols: u16,
    max_rows: u16,
) -> Result<(RgbaImage, Fit), String> {
    raster(&tree(source, fonts)?, cell, max_cols, max_rows)
}

/// 读 SVG：不读外面的东西（`<image>` 只认 `data:` 内嵌的 SVG），`fonts` 是中文字体。回答里写的 `<svg>`、本机的
/// `.svg` 文件、mermaid 图都照它读。
///
/// # Errors
///
/// SVG 读不懂、套得太深（[`depth::MAX_DEPTH`]）、引用绕回自己时返回原因。
pub fn tree(source: &str, fonts: &[String]) -> Result<usvg::Tree, String> {
    let options = usvg::Options {
        font_family: fonts.first().cloned().unwrap_or_default(),
        fontdb: font_db(),
        resources_dir: None,
        image_href_resolver: ImageHrefResolver {
            // 内嵌的 SVG 套的层数和外面的加在一起算。
            resolve_data: Box::new(depth::nested),
            resolve_string: Box::new(|_, _| None),
        },
        ..usvg::Options::default()
    };
    let (doc, levels) = depth::measure(source)?;
    depth::within(levels, || usvg::Tree::from_xmltree(&doc, &options))?.map_err(|e| e.to_string())
}

/// 照 SVG 的自然大小算格子（宽过 `max_cols` 的等比缩），一次渲到那个尺寸，底透明。
///
/// # Errors
///
/// 要的画布太大（[`cells::MAX_PIXELS`]）、申请不下来，尺寸是 0、像素数对不上时返回原因。
pub fn raster(
    tree: &usvg::Tree,
    cell: Cell,
    max_cols: u16,
    max_rows: u16,
) -> Result<(RgbaImage, Fit), String> {
    let size = tree.size();
    raster_at(
        tree,
        (size.width(), size.height()),
        cell,
        max_cols,
        max_rows,
    )
}

/// 照给的大小（像素，`<img>` 写的宽高）算格子、渲出来；和 SVG 的自然大小比例不同的照给的拉伸。
///
/// # Errors
///
/// 要的画布太大（[`cells::MAX_PIXELS`]）、申请不下来，尺寸是 0、像素数对不上时返回原因。
pub fn raster_at(
    tree: &usvg::Tree,
    (width, height): (f32, f32),
    cell: Cell,
    max_cols: u16,
    max_rows: u16,
) -> Result<(RgbaImage, Fit), String> {
    let natural = tree.size();
    let fit = cells::fit(width, height, cell, max_cols, max_rows);
    let (w, h) = fit.pixels(cell);
    let scale = tiny_skia::Transform::from_scale(
        fit.scale * width / natural.width().max(f32::EPSILON),
        fit.scale * height / natural.height().max(f32::EPSILON),
    );
    // 这张画布、交回去的那一份，加上 resvg 画的时候另外占着的（滤镜区域、图案、隔开画的层）。
    let size = (f64::from(w), f64::from(h));
    cells::affordable(2.0 * size.0 * size.1 + budget::peak(tree, scale, size))?;
    let mut pixmap = tiny_skia::Pixmap::from_vec(
        bytes(w, h)?,
        tiny_skia::IntSize::from_wh(w, h).ok_or("图的尺寸是 0")?,
    )
    .ok_or("像素数对不上")?;
    resvg::render(tree, scale, &mut pixmap.as_mut());
    let mut rgba = bytes(w, h)?;
    for (out, p) in rgba.chunks_exact_mut(4).zip(pixmap.pixels()) {
        let c = p.demultiply();
        out.copy_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
    }
    let image = RgbaImage::from_raw(w, h, rgba).ok_or("像素数对不上")?;
    Ok((image, fit))
}

/// `w` × `h` 像素（一像素 4 字节）的一块全 0 的内存，申请不下来交回错误、不 abort。
fn bytes(w: u32, h: u32) -> Result<Vec<u8>, String> {
    let len = u64::from(w)
        .checked_mul(u64::from(h))
        .and_then(|n| n.checked_mul(4))
        .and_then(|n| usize::try_from(n).ok())
        .ok_or("图太大")?;
    let mut data = Vec::new();
    data.try_reserve_exact(len).map_err(|e| e.to_string())?;
    data.resize(len, 0);
    Ok(data)
}

/// 系统字体库，每个进程只扫一遍（字体多的机器上冷启动要一秒多，放在后台线程里第一次用时扫）。
pub fn font_db() -> Arc<fontdb::Database> {
    static DB: OnceLock<Arc<fontdb::Database>> = OnceLock::new();
    DB.get_or_init(|| {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        Arc::new(db)
    })
    .clone()
}

#[cfg(test)]
mod tests;
