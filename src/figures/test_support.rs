//! 测试里摆做好的图：做图的活不交给后台线程，排在收件口里，[`finish`] 当场做完（正文排版的测试要看图那几行的样子）。

use std::sync::mpsc::{self, Receiver};

use image::{DynamicImage, RgbaImage};
use ratatui_image::picker::{Picker, ProtocolType};
use ratatui_image::sliced::SlicedProtocol;

use super::worker::{Done, Job, Outcome};
use super::{Drawn, Figures};

/// 能画图的一份，做图的活排进交回的收件口。
pub fn queued(keep: usize) -> (Figures, Receiver<Job>) {
    let (sender, jobs) = mpsc::channel();
    (Figures::with_jobs(Some(sender), keep), jobs)
}

/// 排着的活都做完：每张做成 `px` 像素宽、`rows` 行高的空图（一格 10×20 像素）。
pub fn finish(figures: &mut Figures, jobs: &Receiver<Job>, px: u32, rows: u16) {
    for job in jobs.try_iter() {
        let mut picker = Picker::halfblocks();
        picker.set_protocol_type(ProtocolType::Kitty);
        let image = DynamicImage::ImageRgba8(RgbaImage::new(px, u32::from(rows) * 20));
        let protocol = SlicedProtocol::new(&picker, image, None).unwrap();
        figures.done(Done {
            key: job.key,
            result: Outcome::Drawn(Drawn {
                protocol,
                rows,
                zoom: None,
            }),
        });
    }
}

/// 在子进程里只跑这个测试程序里的一条（`#[ignore]` 的那条），`limit_kib` 不是 0 时套 `ulimit -v`（KiB，只有 Linux 认，macOS
/// 报 `Invalid argument`，套上限的几条只在 Linux 上跑）：那一条 abort、
/// 栈溢出时只带走子进程，同一个测试程序里别的测试照跑（2026-11-28 审计第三批 MT-36、MT-43，照审计会话写的红测试）。
/// `RUST_MIN_STACK` 去掉：线程照默认的 2 MiB 栈，同出图线程原来那样。
#[cfg(unix)]
pub fn alone(test: &str, limit_kib: u64) -> std::process::Output {
    let exe = std::env::current_exe().expect("测试程序的路径");
    let script = if limit_kib > 0 {
        format!("ulimit -v {limit_kib} && exec \"$0\" \"$@\"")
    } else {
        "exec \"$0\" \"$@\"".to_string()
    };
    std::process::Command::new("sh")
        .arg("-c")
        .arg(script)
        .arg(exe)
        .args([
            test,
            "--exact",
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .env_remove("RUST_MIN_STACK")
        .env("RUST_BACKTRACE", "0")
        .output()
        .expect("起得了子进程")
}

/// 子进程怎么结束的：退出码、信号、stderr 的最后几行（照字取，不切坏中文）。
#[cfg(unix)]
pub fn ended(out: &std::process::Output) -> String {
    use std::os::unix::process::ExitStatusExt;
    let err = String::from_utf8_lossy(&out.stderr);
    let chars: Vec<char> = err.chars().collect();
    let tail: String = chars[chars.len().saturating_sub(600)..].iter().collect();
    format!(
        "退出码 {:?}，信号 {:?}；stderr 末尾：\n{tail}",
        out.status.code(),
        out.status.signal()
    )
}
