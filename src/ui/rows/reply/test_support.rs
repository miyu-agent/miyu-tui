//! 测试里造长回答（`rows/reply`、`row_cache` 的测试共用）。

/// 一篇约 `bytes` 字节的回答：标题、段落、列表、代码块、引用一节一节攒（节与节之间是切口），代码块里带空行（不是切口）。
pub fn long_reply(bytes: usize) -> String {
    let mut text = String::from("\n");
    let mut n = 0;
    while text.len() < bytes {
        n += 1;
        text.push_str(&format!(
            "## 第 {n} 节\n\n这一节讲第 {n} 个例子，**加粗**、`代码`，再长一点好让它在窗口里折成两行，看折行以后接得上接不上。\n\n\
             - 第一条 {n}\n- 第二条\n  接着写的续行\n\n```rust\nfn f_{n}() {{\n\n    let x = {n};\n}}\n```\n\n> 引用 {n}\n\n"
        ));
    }
    text
}
