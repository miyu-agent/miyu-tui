//! 量尺读界面进程内存的两样（只在 Linux 上，`/proc`）：一刻的峰值、常驻、匿名常驻、PSS（[`Mem`]），和一串字在它可写的
//! 内存里出现几次（[`copies`]）。
//!
//! 数份数是读 `/proc/<进程>/mem`：界面是测试进程起的子进程，读得了。超过 glibc 大块门槛（128 KiB，`heap::tune`）的块
//! 单独向系统要，放掉当场还，数到的就是还活着的；小块放掉以后字可能还留在堆里没被盖掉，数到的会多，看大块时不碍事。

use std::fmt;
use std::os::unix::fs::FileExt;

/// 一刻的内存。
#[derive(Debug, Clone, Copy)]
pub struct Mem {
    /// 峰值（`VmHWM`）。
    pub peak: u64,
    /// 常驻（`VmRSS`）。
    pub rss: u64,
    /// 匿名常驻（`RssAnon`）：堆、栈、单独要的大块。
    pub anon: u64,
    /// PSS（`smaps_rollup`）。
    pub pss: u64,
}

impl Mem {
    /// 量进程 `pid` 这一刻的。
    pub fn of(pid: u32) -> Mem {
        Mem {
            peak: super::kb(pid, "status", "VmHWM:"),
            rss: super::kb(pid, "status", "VmRSS:"),
            anon: super::kb(pid, "status", "RssAnon:"),
            pss: super::pss(pid),
        }
    }
}

impl fmt::Display for Mem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mib = super::mib;
        write!(
            f,
            "峰值 {:.1} MiB，常驻 {:.1} MiB，匿名 {:.1} MiB，PSS {:.1} MiB",
            mib(self.peak),
            mib(self.rss),
            mib(self.anon),
            mib(self.pss)
        )
    }
}

/// `needle` 在进程 `pid` 可写的私有内存（堆、匿名映射、栈）里出现在哪几处：每一处写它所在的那一段映射（`[heap]`、
/// 单独要的大块写「匿名 N KiB」）。
pub fn copies(pid: u32, needle: &str) -> Vec<String> {
    let maps = std::fs::read_to_string(format!("/proc/{pid}/maps")).expect("读得到 maps");
    let mem = std::fs::File::open(format!("/proc/{pid}/mem")).expect("读得了子进程的内存");
    let needle = needle.as_bytes();
    let mut found = Vec::new();
    for line in maps.lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        let (Some(range), Some(perms)) = (fields.first(), fields.get(1)) else {
            continue;
        };
        if !perms.starts_with("rw") || !perms.ends_with('p') {
            continue;
        }
        let (start, end) = range.split_once('-').expect("地址段是 起-止");
        let start = u64::from_str_radix(start, 16).expect("是十六进制");
        let end = u64::from_str_radix(end, 16).expect("是十六进制");
        let mut buf = vec![0u8; usize::try_from(end - start).expect("放得下")];
        // 读的时候进程还在跑：那一段刚好被还掉的读不出来，算它没有。
        if mem.read_exact_at(&mut buf, start).is_err() {
            continue;
        }
        let place = match fields.get(5) {
            Some(name) => (*name).to_string(),
            None => format!("匿名 {} KiB", (end - start) / 1024),
        };
        let hits = buf.windows(needle.len()).filter(|w| *w == needle).count();
        found.extend(std::iter::repeat_n(place, hits));
    }
    found
}
