//! 这个会话改过的文件（`changes.rs`）：只算编辑、写入成了的，按文件归在一起、先改的在前，加减行数照每一步合计；撤销掉的、
//! 没成的、命令改的不算。

use serde_json::{Value, json};

use super::{of, trashed};
use crate::config::Config;
use crate::core::ToolStatus;
use crate::transcript::{Entry, Kind, Segment, Step, StepKind, ToolState, Transcript};

fn tool(name: &str, args: Value, state: ToolState, call: &str) -> Step {
    let mut step = Step::new(StepKind::Tool {
        name: name.into(),
        args: args.to_string(),
        parsed: args,
        state,
        output: String::new(),
        said: None,
    });
    step.call_id = Some(call.into());
    step
}

fn ok() -> ToolState {
    ToolState::Done(ToolStatus::Ok)
}

fn segment(id: u64, steps: Vec<Step>, hidden: bool) -> Entry {
    let mut e = Entry::new(id, Kind::Steps, String::new());
    let mut s = Segment::new();
    s.steps = steps;
    e.segment = Some(s);
    e.hidden = hidden;
    e
}

#[test]
fn edits_and_writes_group_by_file_in_first_changed_order() {
    let edit = |old: &str, new: &str| json!({"file_path": "/w/a.rs", "edits": [{"old_string": old, "new_string": new}]});
    let mut t = Transcript::default();
    t.entries.push(segment(
        1,
        vec![
            tool("edit", edit("a\n", "b\nc\n"), ok(), "c1"),
            tool(
                "write",
                json!({"file_path": "/w/new.md", "content": "x\ny\nz\n"}),
                ok(),
                "c2",
            ),
            tool(
                "shell",
                json!({"command": "sed -i s/a/b/ /w/a.rs"}),
                ok(),
                "c3",
            ),
        ],
        false,
    ));
    t.entries.push(segment(
        2,
        vec![
            tool("edit", edit("b\n", "d\n"), ok(), "c4"),
            // 没成的、还在跑的不算
            tool("edit", json!({"file_path": "/w/bad.rs", "edits": [{"old_string": "q", "new_string": "r"}]}), ToolState::Done(ToolStatus::Error), "c5"),
            tool("write", json!({"file_path": "/w/run.md", "content": "1\n"}), ToolState::Running, "c6"),
        ],
        false,
    ));
    // 撤销掉的那一轮不算
    t.entries.push(segment(
        3,
        vec![tool(
            "write",
            json!({"file_path": "/w/undone.md", "content": "1\n"}),
            ok(),
            "c7",
        )],
        true,
    ));
    let config = Config::builtin().unwrap();
    let files = of(&t, &config.timeline);
    let paths: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(
        paths,
        ["/w/a.rs", "/w/new.md"],
        "先改的在前、同一个文件只一行"
    );
    let a = &files[0];
    assert_eq!(a.changes.len(), 2, "改了两次");
    assert_eq!((a.added, a.removed), (3, 2), "两次的加减合起来");
    assert_eq!(a.changes[1].call.as_deref(), Some("c4"));
    assert_eq!((files[1].added, files[1].removed), (3, 0));
}

/// 改了 `n` 个文件、每个一步：每一步的字都不一样，比出来的差异各是各的。
fn many_edits(n: usize) -> Transcript {
    let mut t = Transcript::default();
    let steps = (0..n)
        .map(|i| {
            let args = json!({"file_path": format!("/w/模块{i}.rs"), "edits": [{
                "old_string": format!("fn 旧的{i}() {{\n    println!(\"第{i}步：你好\");\n}}\n"),
                "new_string": format!("fn 新的{i}() {{\n    println!(\"第{i}步：世界\");\n    return;\n}}\n"),
            }]});
            tool("edit", args, ok(), &format!("c{i}"))
        })
        .collect();
    t.entries.push(segment(1, steps, false));
    t
}

#[test]
fn a_second_frame_over_more_than_32_edits_compares_nothing_again() {
    // 2026-11-28 审计第一批第 5 条：侧边栏「文件修改」每帧调一次 `of`；原来每一步都照参数过一遍 `diff::from_args`，差异
    // 缓存只留 32 份、先进先出，照先后循环访问 40 份时每一份都刚好被挤掉，每帧 40 份全部重比。
    let config = Config::builtin().unwrap();
    let t = many_edits(40);
    let before = crate::diff::compared();
    let files = of(&t, &config.timeline);
    assert_eq!(files.len(), 40);
    assert_eq!((files[0].added, files[0].removed), (3, 2));
    assert_eq!(crate::diff::compared() - before, 40, "头一回每步比一次");
    let warmed = crate::diff::compared();
    assert_eq!(of(&t, &config.timeline).len(), 40);
    let again = crate::diff::compared() - warmed;
    assert_eq!(again, 0, "第二帧什么都没变，却又比了 {again} 次");
}

#[test]
fn a_file_moved_to_the_trash_is_known_until_it_is_written_again() {
    let config = Config::builtin().unwrap();
    let real = |p: &str| std::path::Path::new("/w").join(p);
    let write = |path: &str| {
        let args = json!({"file_path": path, "content": "x\n"});
        tool("write", args, ok(), "w")
    };
    let trash = |args: Value, state: ToolState| tool("trash", args, state, "t");
    let gone = |steps: Vec<Step>| {
        let mut t = Transcript::default();
        t.entries.push(segment(1, steps, false));
        trashed(&t, &config.timeline, "/w/src/甲.rs", real)
    };
    let file = || write("/w/src/甲.rs");
    assert!(!gone(vec![file()]), "没删过");
    let whole = json!({"file_path": "/w/src/甲.rs"});
    assert!(gone(vec![file(), trash(whole.clone(), ok())]));
    // 两步的写法不一样：相对的、别名写的；删的是装着它的目录。
    assert!(gone(vec![
        file(),
        trash(json!({"path": "src/甲.rs"}), ok())
    ]));
    assert!(gone(vec![file(), trash(json!({"filePath": "src"}), ok())]));
    // 名字只是开头一样的不算，没成的不算。
    assert!(!gone(vec![
        file(),
        trash(json!({"file_path": "/w/src/甲"}), ok())
    ]));
    let failed = ToolState::Done(ToolStatus::Error);
    assert!(!gone(vec![file(), trash(whole.clone(), failed)]));
    assert!(
        !gone(vec![file(), trash(whole.clone(), ok()), write("src/甲.rs")]),
        "又写回来了"
    );
    // 删它的那一轮撤销了：照没删过。
    let mut t = Transcript::default();
    t.entries.push(segment(1, vec![file()], false));
    t.entries.push(segment(2, vec![trash(whole, ok())], true));
    assert!(!trashed(&t, &config.timeline, "/w/src/甲.rs", real));
}
