//! 画一张 SVG 同一时刻最多占着多少像素的画布（2026-11-28 审计第三批 MT-36，蓝图「图片、公式和 mermaid 图」第 9 条）。
//! resvg 0.47 照滤镜区域、图案的一格建画布，只照写的大小、不和要画的画布求交（`filter/mod.rs` 的 `apply_inner`、`path.rs`
//! 的 `render_pattern_pixmap`）：滤镜区域写成一百万见方就照着申请 4 TB，申请不下来是 abort，`catch_unwind` 接不住。
//! 隔开画的一层（半透明、带滤镜、蒙版、裁剪的组）最大是画布的五倍见方，一层套一层地叠着，也能叠到申请不下来。
//! 这里照 resvg 的画法把整棵树走一遍、估出最多占着多少像素，由调的那边和上限比；升级 resvg 要照新的画法对一遍
//! （`svg/tests.rs` 的大滤镜、大图案、层层隔开几条守着）。

use resvg::tiny_skia::Transform;
use resvg::usvg::{self, Group, ImageKind, Node, Paint, filter};

/// 正在画的那一张画布、隔开画的一层最大多大（resvg 的 `max_bbox`：起头那张画布的五倍见方），都是像素。
#[derive(Clone, Copy)]
struct Room {
    canvas: (f64, f64),
    layer: (f64, f64),
}

impl Room {
    /// resvg 从这么大的画布画起（`resvg::render`）。
    fn new((w, h): (f64, f64)) -> Self {
        Self {
            canvas: (w, h),
            layer: (w * 5.0, h * 5.0),
        }
    }

    /// 在这一层（`canvas`）里画，隔开的层照旧限在起头的五倍见方。
    fn on(self, canvas: (f64, f64)) -> Self {
        Self { canvas, ..self }
    }
}

/// 照 `transform` 把 `tree` 画到 `size`（像素）的画布上，同一时刻另外最多占着多少像素（不算这张画布本身）。
/// 往大里估：分不清先后的照同时占着算。
pub fn peak(tree: &usvg::Tree, transform: Transform, size: (f64, f64)) -> f64 {
    children(tree.root(), transform, Room::new(size))
}

/// 一个个画下去：画完一个的画布就还了，最多是最大的那一个。
fn children(parent: &Group, ts: Transform, room: Room) -> f64 {
    parent
        .children()
        .iter()
        .map(|node| one(node, ts, room))
        .fold(0.0, f64::max)
}

fn one(node: &Node, ts: Transform, room: Room) -> f64 {
    match node {
        Node::Group(group) => self::group(group, ts, room),
        Node::Path(path) => {
            let fill = path.fill().map_or(0.0, |f| pattern(f.paint(), ts, room));
            let stroke = path.stroke().map_or(0.0, |s| pattern(s.paint(), ts, room));
            fill.max(stroke)
        }
        // 内嵌的 SVG 照这一层的大小另开一张画布，从它画起（`image.rs` 的 `render_vector`）。
        Node::Image(image) => match image.kind() {
            ImageKind::SVG(tree) => {
                area(room.canvas) + children(tree.root(), ts, Room::new(room.canvas))
            }
            _ => 0.0,
        },
        Node::Text(text) => group(text.flattened(), ts, room),
    }
}

/// 一个组（`render.rs` 的 `render_group`）：要隔开画的另开一层，里面的、滤镜、裁剪、蒙版都在这一层上画。
fn group(group: &Group, ts: Transform, room: Room) -> f64 {
    let ts = ts.pre_concat(group.transform());
    if !group.should_isolate() {
        return children(group, ts, room);
    }
    let Some(bbox) = group.layer_bounding_box().transform(ts) else {
        // resvg 也不画它。
        return 0.0;
    };
    // 四边各放宽 2 像素（照 resvg），不超过五倍见方。
    let layer = (
        (f64::from(bbox.width()).ceil() + 4.0).min(room.layer.0),
        (f64::from(bbox.height()).ceil() + 4.0).min(room.layer.1),
    );
    let inside = room.on(layer);
    let mut most = children(group, ts, inside);
    for each in group.filters() {
        most = most.max(self::filter(each, ts));
    }
    if let Some(clip) = group.clip_path() {
        most = most.max(self::clip(clip, ts, inside));
    }
    if let Some(mask) = group.mask() {
        most = most.max(self::mask(mask, ts, inside));
    }
    area(layer) + most
}

/// 一个滤镜（`filter/mod.rs` 的 `apply_inner`）：照滤镜区域（不和画布求交）建画布，每一步的结果都留着（后面的步能照名字取
/// 前面的），每一步再算一张取输入时拷的；`feImage` 在区域大小的画布上画它引的那些。
fn filter(effect: &filter::Filter, ts: Transform) -> f64 {
    let Some(region) = effect.rect().transform(ts) else {
        return 0.0;
    };
    let size = (
        f64::from(region.width()).ceil(),
        f64::from(region.height()).ceil(),
    );
    let steps = effect.primitives().len() as f64;
    let mut most = area(size) * (2.0 * steps + 1.0);
    let (sx, sy) = ts.get_scale();
    for step in effect.primitives() {
        if let filter::Kind::Image(image) = step.kind() {
            most += children(image.root(), Transform::from_scale(sx, sy), Room::new(size));
        }
    }
    most
}

/// 一个图案（`path.rs` 的 `render_pattern_pixmap`）：照图案的一格乘上缩放建画布（不和画布求交），在上面画格子里的东西。
fn pattern(paint: &Paint, ts: Transform, room: Room) -> f64 {
    let Paint::Pattern(pattern) = paint else {
        return 0.0;
    };
    let (sx, sy) = ts.pre_concat(pattern.transform()).get_scale();
    let rect = pattern.rect();
    let size = (
        (f64::from(rect.width()) * f64::from(sx)).round(),
        (f64::from(rect.height()) * f64::from(sy)).round(),
    );
    area(size) + children(pattern.root(), Transform::from_scale(sx, sy), room.on(size))
}

/// 裁剪（`clip.rs`）：一张这一层大小的画布，外加一张一像素一字节的 alpha 蒙版（算四分之一），画完里面的再接着套的那一层。
fn clip(clip: &usvg::ClipPath, ts: Transform, room: Room) -> f64 {
    let inner = children(clip.root(), ts.pre_concat(clip.transform()), room);
    let nested = clip
        .clip_path()
        .map_or(0.0, |next| self::clip(next, ts, room));
    area(room.canvas) * 1.25 + inner.max(nested)
}

/// 蒙版（`mask.rs`）：一张这一层大小的画布，外加一张一像素一字节的 alpha 蒙版（算四分之一），画完里面的再接着套的那一层。
fn mask(mask: &usvg::Mask, ts: Transform, room: Room) -> f64 {
    let inner = children(mask.root(), ts, room);
    let nested = mask.mask().map_or(0.0, |next| self::mask(next, ts, room));
    area(room.canvas) * 1.25 + inner.max(nested)
}

fn area((w, h): (f64, f64)) -> f64 {
    w.max(0.0) * h.max(0.0)
}
