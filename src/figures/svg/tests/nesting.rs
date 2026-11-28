//! 套得太深的 SVG 在读以前挡住（2026-11-28 审计第三批 MT-43）：原来撑爆出图线程的栈，栈溢出是 abort，测试照审计会话的
//! 写法放进子进程里跑（`figures::alone`），父测试看子进程有没有被信号结束。元素套的层数之外，roxmltree 读 XML、一个引一个的
//! 图案也照层数递归，一起守着。

use super::{CELL, base64};
use crate::figures::svg::depth::{self, MAX_DEPTH};
use crate::figures::svg::{draw, tree};

const HEAD: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">"#;

/// 一共套 `levels` 层元素：`<svg>` 一层层往里套，最里面一个 `<rect>`。
fn nested_svg(levels: usize) -> String {
    let inner = levels.saturating_sub(2);
    format!(
        r#"{HEAD}{}<rect width="1" height="1"/>{}</svg>"#,
        r#"<svg x="1">"#.repeat(inner),
        "</svg>".repeat(inner)
    )
}

/// `<text>` 里套 `n` 层 `<tspan>`：一共 `n + 2` 层（外面还有 `<svg>`、`<text>`）。
fn nested_tspan(n: usize) -> String {
    format!(
        r#"{HEAD}<text y="9">{}一层层的字{}</text></svg>"#,
        "<tspan>".repeat(n),
        "</tspan>".repeat(n)
    )
}

/// 一个引一个的 `links` 个图案，最后一个形状引最后一个图案：XML 只有三层。
fn pattern_chain(links: usize) -> String {
    let mut s = format!(
        r#"{HEAD}<pattern id="p0" width="10" height="10" patternUnits="userSpaceOnUse"><rect width="10" height="10"/></pattern>"#
    );
    for i in 1..links {
        s.push_str(&format!(
            r##"<pattern id="p{i}" width="10" height="10" patternUnits="userSpaceOnUse"><rect width="10" height="10" fill="url(#p{})"/></pattern>"##,
            i - 1
        ));
    }
    s.push_str(&format!(
        r##"<rect width="10" height="10" fill="url(#p{})"/></svg>"##,
        links.saturating_sub(1)
    ));
    s
}

/// 在和出图线程原来一样的线程里（不设栈大小，默认 2 MiB）读、画一份 SVG：读得了、被拒都行，只要线程回来。
fn in_a_default_thread(svg: String) {
    let handle = std::thread::Builder::new()
        .name("figures-depth".into())
        .spawn(move || draw(&svg, &[], CELL, 80, 200).map(|_| ()))
        .unwrap();
    drop(handle.join().expect("线程回来了"));
}

// 原来 600 层起在 2 MiB 的栈上溢出（审计 t16 F2）；内嵌的 SVG 原来不经这一关，照样溢出。
#[test]
#[ignore = "只由 a_deeply_nested_svg_is_refused_instead_of_overflowing_the_stack 在子进程里跑"]
fn deep_svg_alone() {
    in_a_default_thread(nested_svg(700));
}

#[test]
#[ignore = "同上"]
fn deep_tspan_alone() {
    in_a_default_thread(nested_tspan(700));
}

#[test]
#[ignore = "同上"]
fn deep_inline_image_alone() {
    in_a_default_thread(format!(
        r#"{HEAD}<image href="data:image/svg+xml;base64,{}" width="10" height="10"/></svg>"#,
        base64(nested_svg(700).as_bytes())
    ));
}

// roxmltree 读 XML 照层数递归：`<g>` usvg 不嫌深（到 1024 层才拒），可 5000 层在读成树的时候就溢出。
#[test]
#[ignore = "同上"]
fn deep_xml_alone() {
    in_a_default_thread(format!(
        "{HEAD}{}{}</svg>",
        "<g>".repeat(5000),
        "</g>".repeat(5000)
    ));
}

// 一个引一个的图案：XML 只有三层，原来连 384 个就溢出。
#[test]
#[ignore = "同上"]
fn pattern_chain_alone() {
    in_a_default_thread(pattern_chain(400));
}

#[cfg(unix)]
#[test]
fn a_deeply_nested_svg_is_refused_instead_of_overflowing_the_stack() {
    // 栈溢出是 abort，catch_unwind 接不住：放在子进程里跑。
    for child in [
        "deep_svg_alone",
        "deep_tspan_alone",
        "deep_inline_image_alone",
        "deep_xml_alone",
        "pattern_chain_alone",
        "looping_reference_alone",
    ] {
        let out = crate::figures::alone(&format!("figures::svg::tests::nesting::{child}"), 0);
        assert!(
            out.status.success(),
            "{child}：嵌套很深的 SVG 不该让出图线程栈溢出：{}",
            crate::figures::ended(&out)
        );
    }
}

#[test]
fn nesting_up_to_the_cap_draws_and_past_it_is_refused() {
    // 上限照 2 MiB 的栈定：正好套到上限的在默认栈的线程里照画（测试是调试编法，栈帧比发行版大）。
    for svg in [nested_svg(MAX_DEPTH), nested_tspan(MAX_DEPTH - 2)] {
        let drawn = std::thread::spawn(move || draw(&svg, &[], CELL, 80, 200).is_ok())
            .join()
            .unwrap();
        assert!(drawn);
    }
    assert!(tree(&nested_svg(MAX_DEPTH + 1), &[]).is_err());
    assert!(tree(&nested_tspan(MAX_DEPTH - 1), &[]).is_err());
}

#[test]
fn nesting_counts_inline_svg_images_too() {
    // 内嵌的 SVG 和外面那份的层数加在一起算：外面 `<svg>`、`<image>` 两层，里面 `inner` 层 `<svg>` 加一个 `<rect>`。
    // 加起来正好到上限的照画，多一层的那张内嵌图不画，外面的照画。
    let outer = |inner: usize| {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">"#;
        let picture = format!(
            r#"{}<rect width="10" height="10" fill="red"/>{}"#,
            svg.repeat(inner),
            "</svg>".repeat(inner)
        );
        format!(
            r#"{svg}<image href="data:image/svg+xml;base64,{}" width="10" height="10"/></svg>"#,
            base64(picture.as_bytes())
        )
    };
    let painted = |svg: String| {
        let (image, _) = draw(&svg, &[], CELL, 80, 200).unwrap();
        image.pixels().any(|p| p.0[3] > 0)
    };
    assert!(painted(outer(MAX_DEPTH - 3)));
    assert!(!painted(outer(MAX_DEPTH - 2)));
}

#[test]
fn a_short_pattern_chain_draws_and_a_long_one_is_refused() {
    // 一个图案算两层（图案和里面的形状），外面 `<svg>`、形状两层：连 127 个正好 256 层。
    let drawn = std::thread::spawn(|| draw(&pattern_chain(127), &[], CELL, 80, 200).is_ok())
        .join()
        .unwrap();
    assert!(drawn);
    assert!(tree(&pattern_chain(128), &[]).is_err());
}

/// 绕三个才回来的引用：usvg 认不出来（它只认直接绕回、隔一层绕回），原来一路递归到栈溢出。
fn looping_patterns() -> String {
    format!(
        r##"{HEAD}<pattern id="a" width="5" height="5"><rect width="5" height="5" fill="url(#b)"/></pattern><pattern id="b" width="5" height="5"><rect width="5" height="5" fill="url(#c)"/></pattern><pattern id="c" width="5" height="5"><rect width="5" height="5" fill="url(#a)"/></pattern><rect width="10" height="10" fill="url(#a)"/></svg>"##
    )
}

#[test]
#[ignore = "只由 a_deeply_nested_svg_is_refused_instead_of_overflowing_the_stack 在子进程里跑"]
fn looping_reference_alone() {
    assert!(tree(&looping_patterns(), &[]).is_err());
}

#[test]
fn a_link_to_an_outer_element_is_not_a_loop() {
    // `<a href>` 是链接，不是引用：指着自己外面那一层也照画。
    let link = format!(
        r##"{HEAD}<g id="top"><a href="#top"><rect width="10" height="10"/></a></g></svg>"##
    );
    assert!(tree(&link, &[]).is_ok());
    let looping = looping_patterns();
    let doc = resvg::usvg::roxmltree::Document::parse(&looping).unwrap();
    assert!(depth::reach(&doc).is_err(), "绕回自己的认得出来");
}

#[test]
fn levels_are_counted_from_the_text_without_recursing() {
    // 注释、CDATA、处理指令里的不算，引号中间的 `>`、`/>` 不算，`/>` 收尾的是一层、不往里套。
    let text = r#"<?xml version="1.0"?><a t="/>"><!-- <b><b><b> --><b/><c><![CDATA[<d><d>]]><d u='>'></d></c></a>"#;
    assert_eq!(depth::scan(text), 3);
    // DTD 里实体的值带的元素：引用最多套 10 层，乘 11 往大里估。
    let dtd = r#"<!DOCTYPE a [<!ENTITY e "<b><c/></b>">]><a>&e;</a>"#;
    assert_eq!(depth::scan(dtd), 1 + 2 * 11);
    // 几十万层也照数，不撑爆栈。
    let deep = format!("{}{}", "<a>".repeat(200_000), "</a>".repeat(200_000));
    assert_eq!(depth::scan(&deep), 200_000);
}

#[test]
fn reach_follows_references_and_style_sheets() {
    let reach = |svg: &str| {
        let doc = resvg::usvg::roxmltree::Document::parse(svg).unwrap();
        depth::reach(&doc).unwrap()
    };
    assert_eq!(reach(&pattern_chain(3)), 2 + 2 * 3);
    // `<style>` 里引的往大里估：被引的那个往里走的层数加上去。
    let styled = format!(
        r##"{HEAD}<style>rect {{ fill: url(#p) }}</style><pattern id="p" width="5" height="5"><rect width="5" height="5"/></pattern><rect width="10" height="10"/></svg>"##
    );
    assert_eq!(reach(&styled), 3 + 2);
}
