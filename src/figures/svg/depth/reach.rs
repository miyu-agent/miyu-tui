//! 跟着引用往里走最深能到几层（2026-11-28 审计第三批 MT-43）：usvg 转、resvg 画到引用的地方（`fill="url(#图案)"`、
//! `mask="url(#…)"`、`<use href="#…">` 这些），照引用的那个元素接着往里递归。图案、蒙版、裁剪一个引一个地连成长串，XML
//! 只有两三层也会撑爆栈（2 MiB 的栈上图案连 384 个就溢出）。引用绕回自己的当画不出来：usvg 只认得出直接绕回、隔一层绕回
//! 的两种（`svgtree/parse.rs` 的 `fix_recursive_*`），绕得更远的一路递归下去。
//! `<style>` 里写的 `url(#…)` 分不清用在哪个元素上，往大里估：每个被它引的元素往里走的层数都加上去。

use std::collections::HashMap;

use resvg::usvg::roxmltree::{Document, Node, NodeId};

/// 跟着 `href="#…"` 引别的元素的几种元素（usvg 照它往里读的；`<a href>` 是链接，不算）。
const HREF: [&str; 9] = [
    "use",
    "pattern",
    "linearGradient",
    "radialGradient",
    "filter",
    "textPath",
    "tref",
    "feImage",
    "mpath",
];

/// 从文档的根往下、跟着引用往里，最深能到几层元素。
///
/// # Errors
///
/// 引用绕回了自己时交回那一句。
pub fn reach(doc: &Document) -> Result<usize, String> {
    let ids: HashMap<&str, Node> = doc
        .descendants()
        .filter_map(|n| n.attribute("id").map(|id| (id, n)))
        .collect();
    let mut best = Best::default();
    let most = best.from(doc.root(), &ids)?;
    // `<style>` 里引的：每个都可能接在这条路的后面，往大里估都加上。
    let mut extra = 0usize;
    for style in doc.descendants().filter(|n| n.has_tag_name("style")) {
        for id in style.text().map(links).unwrap_or_default() {
            if let Some(target) = ids.get(id) {
                extra = extra.saturating_add(best.from(*target, &ids)?);
            }
        }
    }
    Ok(most.saturating_add(extra))
}

/// 一个元素往下、跟着引用往里最深几层：一个个元素记着，同一个只算一遍。
#[derive(Default)]
struct Best {
    /// 算好的层数；还在算的（顺着它往里走着）是 `None`。
    seen: HashMap<NodeId, Option<usize>>,
}

impl Best {
    /// 从 `start` 往下走，不递归（自己数层数不能撑爆栈）：一路记着走到哪个元素、它还有哪几条没走、往下最深几层。
    fn from(&mut self, start: Node, ids: &HashMap<&str, Node>) -> Result<usize, String> {
        if let Some(Some(done)) = self.seen.get(&start.id()) {
            return Ok(*done);
        }
        self.seen.insert(start.id(), None);
        let mut path = vec![(start, next(start, ids), 0usize)];
        loop {
            let Some((node, todo, most)) = path.last_mut() else {
                return Ok(0);
            };
            if let Some(go) = todo.pop() {
                match self.seen.get(&go.id()).copied() {
                    Some(Some(done)) => *most = (*most).max(done),
                    Some(None) => return Err("SVG 的引用绕回了自己".to_string()),
                    None => {
                        self.seen.insert(go.id(), None);
                        path.push((go, next(go, ids), 0));
                    }
                }
                continue;
            }
            let (id, levels) = (node.id(), *most + usize::from(node.is_element()));
            self.seen.insert(id, Some(levels));
            path.pop();
            match path.last_mut() {
                Some((_, _, most)) => *most = (*most).max(levels),
                None => return Ok(levels),
            }
        }
    }
}

/// 从这个元素往下一步能走到的：子元素，和它引的元素。
fn next<'a, 'input>(
    node: Node<'a, 'input>,
    ids: &HashMap<&str, Node<'a, 'input>>,
) -> Vec<Node<'a, 'input>> {
    let mut out: Vec<Node> = node.children().filter(Node::is_element).collect();
    for attr in node.attributes() {
        let value = attr.value();
        let href = attr.name() == "href" && HREF.contains(&node.tag_name().name());
        let targets = links(value)
            .into_iter()
            .chain(href.then(|| value.trim().strip_prefix('#')).flatten());
        out.extend(targets.filter_map(|id| ids.get(id).copied()));
    }
    out
}

/// 一段字里的 `url(#…)` 引了哪几个编号。
fn links(text: &str) -> Vec<&str> {
    text.split("url(")
        .skip(1)
        .filter_map(|rest| {
            let inside = rest.split(')').next()?.trim().trim_matches(['"', '\'']);
            inside.strip_prefix('#')
        })
        .collect()
}
