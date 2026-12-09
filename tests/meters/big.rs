//! 量尺：长回答、大段粘贴的内存（蓝图 `tui.md`「量尺」长回答、大段粘贴那两段；2026-12-09 主人定把 LiteMiyu 2 的轻量化
//! 搬过来，lite2 清单第 6、7 项）。和「回答、粘贴本身多大」比倍数：十倍、几十倍就是有问题。
//!
//! 每一步量四样：峰值（`VmHWM`）、常驻（`VmRSS`）、匿名常驻（`RssAnon`，字存几份看它）、PSS；再数这段字在界面的内存里
//! 有几份（[`super::scan::copies`]）。

use std::time::Duration;

use miyu_session::testkit::{Play, Script};

use super::scan::{Mem, copies};
use super::support::{Home, Tui};

/// 回答里、粘贴里各放一次的记号：数它在内存里出现几次，就是那段字留了几份。
const MARK: &str = "QZXMARKQZX";

/// 长回答收完，匿名常驻比首页多的最多是回答的几倍（2026-12-09 主人定）：改前 1 MiB 28 倍、4 MiB 15 倍，改后 2.3、1.3～1.8 倍。
const KEPT_TIMES: u64 = 5;
/// 长回答收完，峰值比首页的常驻多的最多是回答的几倍：改后 1 MiB 4.4～4.7 倍、4 MiB 4.1～4.4 倍（假模型把整篇当一个增量一口气
/// 推来，收那一下读协议、拆 JSON、接进正文各有一份，和回答一样大），留一倍多的余量给别的机器；改前 35、21 倍都拦得住。
const PEAK_TIMES: u64 = 10;
/// 大段粘贴发出去以后，原文在界面内存里最多几份：改后 2 份（共用的那一份、crossterm 解析按键的缓冲），改前 6 份。照份数拦不照
/// 常驻：600 kB 的大块都单独向系统要，数到的就是活着的，份数每次一样；常驻差的 1.2～1.3 MiB 里有别的零碎，跟着机器抖。
const PASTE_COPIES: usize = 3;

/// 一段像真回答的 Markdown：标题、段落、列表、代码块、引用，一节一节攒到至少 `bytes` 字节；正中那一节的段落里带一次
/// [`MARK`]。不带链接和路径（链接卡片、问文件在不在会另起事）。
fn answer(bytes: usize) -> &'static str {
    let mut text = String::with_capacity(bytes + 2048);
    let mut n = 0usize;
    while text.len() < bytes {
        n += 1;
        let mark = if text.len() < bytes / 2 && text.len() + 1400 >= bytes / 2 {
            MARK
        } else {
            ""
        };
        text.push_str(&format!(
            "## 第 {n} 节：排版与内存\n\n\
             这一节讲第 {n} 个例子{mark}：终端把一段 Markdown 排成行，每一行记着样式和字。The renderer wraps long \
             lines at the window width, keeps a style for every span, and remembers how many rows each entry \
             takes. 第 {n} 段的第二句再长一点，好让它在一百列的窗口里折成两三行，看折行以后多出来的架子有多大。\n\n\
             - 第一条：解析了 {n} 次\n\
             - 第二条：**加粗的字** 和 `行内代码 {n}`\n\
             - 第三条：*斜体*，后面跟一个数 {n}\n\
             \n\
             ```rust\n\
             fn section_{n}(rows: &[u8]) -> usize {{\n    \
                 let kept = rows.iter().filter(|r| **r > 0).count();\n    \
                 kept + {n}\n\
             }}\n\
             ```\n\n\
             > 引用：第 {n} 节到这里结束。\n\n"
        ));
    }
    Box::leak(text.into_boxed_str())
}

/// 一段像日志的大段粘贴，至少 `bytes` 字节，正中一行带一次 [`MARK`]。
fn log(bytes: usize) -> String {
    let mut text = String::with_capacity(bytes + 256);
    let mut n = 0usize;
    while text.len() < bytes {
        n += 1;
        let mark = if text.len() < bytes / 2 && text.len() + 100 >= bytes / 2 {
            MARK
        } else {
            ""
        };
        text.push_str(&format!(
            "2026-12-09 12:{:02}:{:02}.{:03} INFO worker-{} 处理请求 id={n} 用时 12 ms 状态 ok{mark}\n",
            n / 3600 % 60,
            n / 60 % 60,
            n % 1000,
            n % 8
        ));
    }
    text
}

/// 停一停、让界面画完、过了还堆的那 2 秒（`layout.json` 的 `trim_after_ms`），量一下：交回内存和记号有几份。
fn settle(tui: &mut Tui, what: &str) -> (Mem, usize) {
    tui.pump(Duration::from_secs(4));
    let pid = tui.pid().expect("有进程号");
    let mem = Mem::of(pid);
    let found = copies(pid, MARK);
    println!("  {what}：{mem}，记号 {} 份 {found:?}", found.len());
    (mem, found.len())
}

/// 首页问一句，她答 `bytes` 字节的长回答：收完、开新会话回到首页，各量一次。
fn long_answer(bytes: usize) {
    let text = answer(bytes);
    let home = Home::new(Script::new([Play::Says(text)]));
    let mut tui = home.tui("zh_CN.UTF-8");
    tui.wait_for("Tab 切换权限级别");
    println!("长回答 {:.2} MiB：", super::mib(text.len() as u64));
    let (start, _) = settle(&mut tui, "首页");
    tui.say("写一篇长的");
    tui.wait_at_bottom_for_done();
    let (done, _) = settle(&mut tui, "收完");
    tui.say("/new");
    tui.wait_until("回到首页", |lines| {
        !super::support::has(lines, "节到这里结束")
    });
    let (back, _) = settle(&mut tui, "开新会话");
    let size = text.len() as u64;
    let (peak, kept) = (
        done.peak.saturating_sub(start.rss),
        done.anon.saturating_sub(start.anon),
    );
    println!(
        "  峰值比首页多 {:.1} MiB（回答的 {:.1} 倍），收完匿名多 {:.1} MiB（{:.1} 倍），回到首页匿名多 {:.1} MiB",
        super::mib(done.peak.saturating_sub(start.rss)),
        done.peak.saturating_sub(start.rss) as f64 / size as f64,
        super::mib(done.anon.saturating_sub(start.anon)),
        done.anon.saturating_sub(start.anon) as f64 / size as f64,
        super::mib(back.anon.saturating_sub(start.anon)),
    );
    assert!(
        kept <= KEPT_TIMES * size,
        "收完匿名多 {:.1} MiB，超过回答的 {KEPT_TIMES} 倍",
        super::mib(kept)
    );
    assert!(
        peak <= PEAK_TIMES * size,
        "峰值多 {:.1} MiB，超过回答的 {PEAK_TIMES} 倍",
        super::mib(peak)
    );
}

#[test]
#[ignore = "量尺：CI 单独一步用 release 编、一个一个跑"]
fn a_one_megabyte_answer() {
    long_answer(1024 * 1024);
}

#[test]
#[ignore = "量尺：CI 单独一步用 release 编、一个一个跑"]
fn a_four_megabyte_answer() {
    long_answer(4 * 1024 * 1024);
}

#[test]
#[ignore = "量尺：CI 单独一步用 release 编、一个一个跑"]
fn a_big_paste() {
    let paste = log(600 * 1000);
    let home = Home::new(Script::new([Play::Says("收到。")]));
    let mut tui = home.tui("zh_CN.UTF-8");
    tui.wait_for("Tab 切换权限级别");
    println!("粘贴 {:.0} kB：", paste.len() as f64 / 1000.0);
    let (start, _) = settle(&mut tui, "粘贴前");
    tui.send(format!("\x1b[200~{paste}\x1b[201~").as_bytes());
    tui.wait_for("[已粘贴 ");
    let (pasted, _) = settle(&mut tui, "粘贴后");
    tui.send(b"\r");
    tui.wait_for("收到。");
    let (sent, found) = settle(&mut tui, "发出去以后");
    let size = paste.len() as u64;
    println!(
        "  匿名比粘贴前多：粘贴后 {:.2} MiB（{:.1} 份），发出去以后 {:.2} MiB（{:.1} 份）",
        super::mib(pasted.anon.saturating_sub(start.anon)),
        pasted.anon.saturating_sub(start.anon) as f64 / size as f64,
        super::mib(sent.anon.saturating_sub(start.anon)),
        sent.anon.saturating_sub(start.anon) as f64 / size as f64,
    );
    assert!(
        found <= PASTE_COPIES,
        "发出去以后原文留了 {found} 份，最多 {PASTE_COPIES} 份"
    );
}
