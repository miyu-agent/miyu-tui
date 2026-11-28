//! 要的画布太大的 SVG 在画以前挡住（2026-11-28 审计第三批 MT-36）：原来申请画布失败是 abort，测试照审计会话的写法放进
//! 子进程里跑（`figures::alone`），父测试看子进程有没有被信号结束。

use super::CELL;
use crate::figures::svg::draw;

/// 滤镜区域：resvg 0.47 照写的建画布，不和画布求交（`filter/mod.rs` 的 `apply_inner`），这里是 4 TB。
#[test]
#[ignore = "只由 a_canvas_too_big_to_allocate_is_refused_before_drawing 套着内存上限在子进程里跑"]
fn huge_filter_region_alone() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><filter id="f" filterUnits="userSpaceOnUse" x="-500000" y="-500000" width="1000000" height="1000000"><feFlood flood-color="red"/></filter><rect width="10" height="10" filter="url(#f)"/></svg>"##;
    assert!(draw(svg, &[], CELL, 80, 200).is_err());
}

/// 图案的一格：同样照写的建（`path.rs` 的 `render_pattern_pixmap`）。
#[test]
#[ignore = "同上"]
fn huge_pattern_tile_alone() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><pattern id="p" width="1000000" height="1000000" patternUnits="userSpaceOnUse"><rect width="10" height="10"/></pattern><rect width="10" height="10" fill="url(#p)"/></svg>"##;
    assert!(draw(svg, &[], CELL, 80, 200).is_err());
}

/// 隔开画的层一层套一层：每层最大是画布的五倍见方（800×4000 的图一层 320 MB），套五层是 1.6 GB。
#[test]
#[ignore = "同上"]
fn stacked_huge_layers_alone() {
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="800" height="4000">{}<rect x="-100000" y="-100000" width="200000" height="200000"/>{}</svg>"#,
        r#"<g opacity="0.5">"#.repeat(5),
        "</g>".repeat(5)
    );
    assert!(draw(&svg, &[], CELL, 80, 200).is_err());
}

// 只在 Linux 上跑：macOS 不让改地址空间上限（`ulimit -v` 报 `cannot modify limit: Invalid argument`），不套上限的话原来那样会真去申请几 TB。
#[cfg(target_os = "linux")]
#[test]
fn a_canvas_too_big_to_allocate_is_refused_before_drawing() {
    // 子进程套 1.5 GiB 的地址空间上限，原来申请失败当场 abort（`memory allocation of 4000000000000 bytes failed`）。
    for child in [
        "huge_filter_region_alone",
        "huge_pattern_tile_alone",
        "stacked_huge_layers_alone",
    ] {
        let out = crate::figures::alone(
            &format!("figures::svg::tests::canvas::{child}"),
            3 * 512 * 1024,
        );
        assert!(
            out.status.success(),
            "{child}：要的画布太大的 SVG 不该让进程结束：{}",
            crate::figures::ended(&out)
        );
    }
}

#[test]
fn ordinary_layers_filters_and_patterns_still_draw() {
    // 挡的是大得画不了的：画布里头的滤镜、图案、半透明的组照画。
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="100"><filter id="f"><feGaussianBlur stdDeviation="2"/></filter><pattern id="p" width="10" height="10" patternUnits="userSpaceOnUse"><rect width="5" height="5" fill="red"/></pattern><g opacity="0.5"><g opacity="0.5"><rect width="200" height="100" fill="url(#p)" filter="url(#f)"/></g></g></svg>"##;
    let (image, _) = draw(svg, &[], CELL, 80, 200).unwrap();
    assert!(image.pixels().any(|p| p.0[3] > 0));
}
