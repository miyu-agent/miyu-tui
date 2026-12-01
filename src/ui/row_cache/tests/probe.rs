//! 画帧不当场问文件系统（2026-11-28 审计第一批第 7 条）：展示的文件改没改、步骤标题和回答里的路径在不在，原来每帧在主线程
//! 上 `stat`（展示的文件卡片还整个读进来数行数），路径在挂死的网络盘上时界面卡死。现在在后台问，问回来以前照「不知道」画
//! （不画成能点的），问回来了叫醒、重排用到它的那几条。

use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use serde_json::json;

use super::super::{Plan, RowCache, build};
use crate::core::ToolStatus;
use crate::probe::{cap_flying, fs_calls, run_in_background, settle};
use crate::transcript::{Kind, Segment, Step, StepKind, ToolState, Transcript};
use crate::ui::test_support::{Fixture, fresh_rows};

/// 在临时目录里写几个文件（每个两行），交回绝对路径。
fn scratch_files(tag: &str, names: &[&str]) -> Vec<String> {
    let dir = std::env::temp_dir().join(format!("miyu-tui-probe-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let dir = dir.canonicalize().unwrap();
    names
        .iter()
        .map(|name| {
            let file = dir.join(name);
            std::fs::write(&file, "第一行\n第二行\n").unwrap();
            file.display().to_string()
        })
        .collect()
}

/// 这个线程以后在后台问；交回叫醒了几次。
fn background() -> Arc<AtomicUsize> {
    let woke = Arc::new(AtomicUsize::new(0));
    let count = woke.clone();
    run_in_background(Arc::new(move || {
        count.fetch_add(1, Ordering::SeqCst);
    }));
    woke
}

/// 照主循环那样画到答案不再变：画一帧（问还不知道的），等后台在问的都回来，答案变了就再画一帧。交回最后一帧。
fn until_answered<T>(mut draw: impl FnMut() -> T) -> T {
    for _ in 0..20 {
        let before = crate::probe::revision();
        let rows = draw();
        settle();
        if crate::probe::revision() == before {
            return rows;
        }
    }
    panic!("画了 20 帧答案还在变");
}

/// 排好的行里每一行的字。
fn texts(rows: &super::super::Rows) -> Vec<String> {
    rows.present().map(|r| r.line.to_string()).collect()
}

#[test]
fn a_shown_file_is_not_looked_at_on_the_drawing_thread() {
    let woke = background();
    let f = Fixture::new();
    let [path] = scratch_files("shown", &["报告.html"]).try_into().unwrap();
    let mut t = Transcript::default();
    t.note(Kind::User, "把报告给我看看".into());
    t.note(Kind::Shown, String::new());
    t.entries.last_mut().unwrap().shown = Some(crate::core::Shown {
        path,
        modified: None,
        name: "报告.html".into(),
        media_type: "text/html".into(),
        size: "第一行\n第二行\n".len() as u64,
        title: Some("周报".into()),
        language: None,
    });
    let two = f.config.text.shown.lines.replace("{n}", "2");
    let ctx = f.ctx();
    let cache = RefCell::new(RowCache::default());
    let before = fs_calls();
    let rows = build(&t.entries, &ctx, &cache, Plan::all());
    build(&t.entries, &ctx, &cache, Plan::all());
    let calls = fs_calls() - before;
    assert_eq!(calls, 0, "画了两帧，在画的线程上问了 {calls} 次文件系统");
    assert!(
        !texts(&rows).iter().any(|l| l.contains(&two)),
        "还没数好的不写行数"
    );
    // 先问回来在不在、改没改，重排时再去数几行。
    settle();
    assert!(woke.load(Ordering::SeqCst) > 0, "问回来了叫醒主循环");
    build(&t.entries, &ctx, &cache, Plan::all());
    settle();
    let rows = build(&t.entries, &ctx, &cache, Plan::all());
    assert!(
        texts(&rows).iter().any(|l| l.contains(&two)),
        "{:#?}",
        texts(&rows)
    );
    assert_eq!(
        texts(&rows),
        texts_of(&fresh_rows(&t.entries, &ctx)),
        "和整份重排一样"
    );
    assert_eq!(fs_calls(), before, "问回来以后照记着的画");
}

/// 能点的路径有几个：照打开的地址数，长路径折成两行的算一个（macOS 的临时目录很长）。
fn linked<'a>(rows: impl Iterator<Item = &'a crate::ui::rows::Row>) -> usize {
    let urls: std::collections::HashSet<&str> = rows
        .flat_map(|r| r.links().iter().map(|(_, _, url)| url.as_str()))
        .collect();
    urls.len()
}

fn texts_of(rows: &[crate::ui::rows::Row]) -> Vec<String> {
    rows.iter().map(|r| r.line.to_string()).collect()
}

/// 进行中的一段三步、一句回答，各带一个路径（三步的标题、回答里的一个）：交回装好人话的测具和正文。
fn live_scene(tag: &str) -> (Fixture, Transcript) {
    let mut f = Fixture::new();
    let face = |name: &str| json!({"name": name, "subject": "path"});
    f.human = crate::human::Human::from_reply(&json!({"language": "zh", "tools": {
        "read": face("读取"), "edit": face("编辑"), "write": face("写入")}}));
    let paths = scratch_files(tag, &["甲.rs", "乙.rs", "丙.rs", "丁.rs"]);
    let t0 = Instant::now();
    let mut seg = Segment::new();
    for (k, path) in paths[..3].iter().enumerate() {
        let mut s = Step::new(StepKind::Tool {
            name: ["read", "edit", "write"][k].into(),
            args: String::new(),
            parsed: json!({"path": path}),
            state: ToolState::Done(ToolStatus::Ok),
            output: "好".into(),
            said: None,
        });
        s.started = t0;
        s.took = Some(Duration::from_secs(1));
        seg.steps.push(s);
    }
    // 人点开着（不限高度，三步都露着）、还在进行：她还在想下一步（指纹是 `None`，每帧重排）。
    seg.open = Some(true);
    seg.steps.push(Step::new(StepKind::Thought {
        text: "再看看别的文件".into(),
    }));
    let mut t = Transcript::default();
    t.note(Kind::User, "改一下这三个文件".into());
    t.note(Kind::Steps, String::new());
    t.entries.last_mut().unwrap().segment = Some(seg);
    // 每个路径头一帧只问一次（同一个问题后台问回来得快的，同一帧后面再问就知道了）。
    t.note(Kind::Reply, format!("改好了：`{}`", paths[3]));
    (f, t)
}

#[test]
fn paths_in_live_step_titles_and_replies_link_only_once_known() {
    let woke = background();
    let (f, t) = live_scene("live");
    let ctx = f.ctx();
    let cache = RefCell::new(RowCache::default());
    let links = |rows: &super::super::Rows| linked(rows.present());
    let before = fs_calls();
    let rows = build(&t.entries, &ctx, &cache, Plan::all());
    build(&t.entries, &ctx, &cache, Plan::all());
    let calls = fs_calls() - before;
    assert_eq!(calls, 0, "画了两帧，在画的线程上问了 {calls} 次文件系统");
    assert_eq!(links(&rows), 0, "还不知道在不在的不画成能点的");
    settle();
    assert!(woke.load(Ordering::SeqCst) > 0);
    // 同时在后台问的有上限（`probe` 的 `MOST_FLYING`）：超出的那几件这两帧没发出去，照主循环那样，问回来叫醒、重画时接着发，
    // 画到答案不再变为止（2026-12-01：原来只等一次就断言，机器忙时第二帧位置还没空出来，剩下的没发，偶尔只有 1 个能点）
    let rows = until_answered(|| build(&t.entries, &ctx, &cache, Plan::all()));
    assert_eq!(links(&rows), 4, "三步的标题、回答里的一个路径都能点了");
    assert_eq!(fs_calls(), before);
}

/// 排一条的半路答案回来了，不能当成已经照新答案排过（2026-12-01：行缓存原来排完才记账的版本，排的时候问到的答案半路回来、版本
/// 加了，指纹里记的是新版本，排出来的却照「不知道」，以后答案不再变就一直用这份旧行，步骤标题里的路径一直不能点）。同时在问的
/// 上限调成 2，问的比上限多，答案常在排的半路回来；跑 20 遍，原来大多数遍里只有 1 个能点。
#[test]
fn an_answer_that_comes_back_while_an_entry_is_laid_is_not_missed() {
    for round in 0..20 {
        let _woke = background();
        cap_flying(2);
        let (f, t) = live_scene(&format!("mid-{round}"));
        let ctx = f.ctx();
        let cache = RefCell::new(RowCache::default());
        build(&t.entries, &ctx, &cache, Plan::all());
        build(&t.entries, &ctx, &cache, Plan::all());
        settle();
        let rows = until_answered(|| build(&t.entries, &ctx, &cache, Plan::all()));
        assert_eq!(linked(rows.present()), 4, "第 {round} 遍");
    }
}

#[test]
fn without_a_main_loop_paths_are_looked_at_on_the_spot() {
    // 没装叫醒的线程（shellhook 印一轮就走）：照旧当场问，第一回就画成能点的。
    let f = Fixture::new();
    let paths = scratch_files("inline", &["戊.rs"]);
    let mut t = Transcript::default();
    t.note(Kind::Reply, format!("见 `{}`", paths[0]));
    let ctx = f.ctx();
    let before = fs_calls();
    let rows = fresh_rows(&t.entries, &ctx);
    assert_eq!(linked(rows.iter()), 1);
    assert!(fs_calls() > before, "当场问的");
}
