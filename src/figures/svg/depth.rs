//! SVG 套了几层（2026-11-28 审计第三批 MT-43，蓝图「图片、公式和 mermaid 图」第 6c 条）：roxmltree 读 XML，usvg 转，
//! resvg 画，都照层数递归，栈溢出是 abort，`catch_unwind` 接不住，终端也收不回来；所以读以前先数，超过 [`MAX_DEPTH`] 的
//! 当画不出来。数两遍：先照原文数元素套了几层（`scan.rs`：roxmltree 自己就照层数递归），读成树以后再跟着引用往里数
//! （`reach.rs`：图案、蒙版、裁剪一个引一个地连成长串，XML 只有两三层也一样撑爆栈）。
//! 内嵌的 SVG（`<image href="data:image/svg+xml…">`）是读外面那份的半中间接着往里读的，层数和外面的加在一起算。

mod reach;
mod scan;

use std::cell::Cell;
use std::sync::Arc;

use resvg::usvg::{self, ImageHrefResolver, ImageKind, roxmltree};

pub use reach::reach;
pub use scan::scan;

/// 最多套几层：元素套的层数加上跟着引用往里走的，外面的加上内嵌的。照 2026-11-28 在 2 MiB 的栈上实测定（usvg 0.47 读、
/// resvg 画）：发行编法（fat LTO）`<svg>` 套 256 层照画、384 层溢出，`<tspan>` 600 层、蒙版连 512 个、图案连 384 个
/// （一个算两层：图案和里面的形状）溢出；调试编法（opt-level 1）`<svg>`、`<tspan>` 512 层照画、600 层溢出，roxmltree 只读不转
/// `<g>` 套 5000 层溢出。最费栈的发行编法 `<svg>` 一层约 5.5 KB，256 层约 1.4 MB：出图线程的栈开到 8 MiB（`worker.rs`），
/// 用掉不到五分之一；测试在默认的 2 MiB 上跑调试编法，也放得下。模型、mermaid 画的图套不到二三十层。
pub const MAX_DEPTH: usize = 256;

thread_local! {
    /// 这个线程上正在读的几份 SVG（外面的、内嵌在里面的）一共用了几层。
    static USED: Cell<usize> = const { Cell::new(0) };
}

/// 读 SVG 照 usvg 自己的读法：认 DTD（`usvg::Tree::from_str` 同样这么开）。
pub fn xml<'a>() -> roxmltree::ParsingOptions<'a> {
    roxmltree::ParsingOptions {
        allow_dtd: true,
        ..roxmltree::ParsingOptions::default()
    }
}

/// 数完两遍、读成树：交回树和它用了几层。
///
/// # Errors
///
/// 套得太深、引用绕回自己、XML 读不懂时交回那一句。
pub fn measure(text: &str) -> Result<(roxmltree::Document<'_>, usize), String> {
    let rough = scan(text);
    if rough > MAX_DEPTH {
        return Err(too_deep(rough));
    }
    let doc = roxmltree::Document::parse_with_options(text, xml()).map_err(|e| e.to_string())?;
    let levels = reach(&doc)?;
    Ok((doc, levels))
}

/// 在这个线程上读一份用了 `levels` 层的 SVG：加上外面正在读的超过 [`MAX_DEPTH`] 的不读，没超的照 `read` 读，读完（panic
/// 了也算）把这几层还回去。
///
/// # Errors
///
/// 套得太深时交回那一句。
pub fn within<T>(levels: usize, read: impl FnOnce() -> T) -> Result<T, String> {
    let before = USED.with(Cell::get);
    let total = before.saturating_add(levels);
    if total > MAX_DEPTH {
        return Err(too_deep(total));
    }
    USED.with(|used| used.set(total));
    let _restore = Restore(before);
    Ok(read())
}

fn too_deep(levels: usize) -> String {
    format!("SVG 套了 {levels} 层，超过 {MAX_DEPTH} 层")
}

/// 读完把用掉的层数还回去。
struct Restore(usize);

impl Drop for Restore {
    fn drop(&mut self) {
        USED.with(|used| used.set(self.0));
    }
}

/// `<image>` 里 `data:` 内嵌的东西怎么读：usvg 会当 SVG 读的照外面那份的层数接着算、套太深的不画，别的照 usvg 默认的读法
/// （位图没开解码，照旧不画）。
pub fn nested(mime: &str, data: Arc<Vec<u8>>, options: &usvg::Options) -> Option<ImageKind> {
    let default = ImageHrefResolver::default_data_resolver();
    // usvg 默认当 SVG 读的：`image/svg+xml`，和认不出是位图的 `text/plain`；`.svgz` 先解压。
    if mime != "image/svg+xml" && mime != "text/plain" {
        return default(mime, data, options);
    }
    let unpacked;
    let bytes = if data.starts_with(&[0x1f, 0x8b]) {
        match usvg::decompress_svgz(&data) {
            Ok(text) => {
                unpacked = text;
                unpacked.as_slice()
            }
            // 解不开的 usvg 自己也读不成，交给它。
            Err(_) => return default(mime, data, options),
        }
    } else {
        data.as_slice()
    };
    let Ok(text) = std::str::from_utf8(bytes) else {
        // 不是字：位图，交给默认的读法（没开解码，不画）。
        return default(mime, data, options);
    };
    let levels = match measure(text) {
        Ok((_, levels)) => levels,
        // 套太深的、引用绕回自己的不画；XML 读不懂的 usvg 照样读不成，也不画。
        Err(_) => return None,
    };
    // 加上外面的超了：这一张内嵌的图不画（`None`），外面的照画。
    within(levels, || default(mime, data, options)).unwrap_or_default()
}
