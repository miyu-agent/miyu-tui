//! 把一条通知交给 Miyu.app 里的程序（蓝图 `tui.md`「系统通知」第 9 条）：`miyu-applet --notify`，标准输入写一份 JSON 后关掉，读到
//! 一行 `shown` 就是交给系统了。没读到的（退了、到时没说、起不来）结束它、收尸，由叫它的退回。交到了的可以接着活着等人点。

use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde::Serialize;

/// 一份 JSON 最多多大。
const REQUEST_MAX: usize = 64 * 1024;
/// 读它印的字时一行最多这么长。
const LINE_MAX: u64 = 256;
/// 到时结束它以后，再看一眼结束以前有没有说过交到了。
const LAST_WORD: Duration = Duration::from_millis(200);
/// 它关了标准输出却没退的，隔多久看一次退了没有（平常关了就是退了，看一次就完）。
const REAP: Duration = Duration::from_millis(200);

/// 交给它的那一份（两边约定的格式）。
#[derive(Debug, Serialize)]
pub struct Request<'a> {
    v: u8,
    title: &'a str,
    body: &'a str,
    image: Option<&'a str>,
    activate: Option<&'a str>,
    tag: &'a str,
}

impl<'a> Request<'a> {
    /// 图片只要绝对路径；终端的应用编号只许字母、数字、`.`、`-`。不合的当没有。
    pub fn new(
        (title, body): (&'a str, &'a str),
        image: Option<&'a Path>,
        activate: Option<&'a str>,
        tag: &'a str,
    ) -> Self {
        let fine = |c: char| c.is_ascii_alphanumeric() || c == '.' || c == '-';
        Self {
            v: 1,
            title,
            body,
            image: image.filter(|p| p.is_absolute()).and_then(Path::to_str),
            activate: activate.filter(|id| !id.is_empty() && id.chars().all(fine)),
            tag,
        }
    }

    /// 写成 JSON；太大的先把标题截到一半以内，剩下的都给正文。这样还是太大的是 `None`。
    pub fn encode(mut self) -> Option<Vec<u8>> {
        let json = serde_json::to_vec(&self).ok()?;
        if json.len() <= REQUEST_MAX {
            return Some(json);
        }
        self.title = fitting(self.title, REQUEST_MAX / 2);
        let body = std::mem::take(&mut self.body);
        let rest = REQUEST_MAX.checked_sub(serde_json::to_vec(&self).ok()?.len())?;
        self.body = fitting(body, rest);
        serde_json::to_vec(&self).ok()
    }
}

/// 最长的一截开头，写进 JSON 的字符串不超过 `max` 个字节。
fn fitting(text: &str, max: usize) -> &str {
    let mut used = 0;
    let end = text.char_indices().find(|(_, c)| {
        used += match c {
            '"' | '\\' | '\n' | '\r' | '\t' | '\u{8}' | '\u{c}' => 2,
            '\0'..='\u{1f}' => 6,
            c => c.len_utf8(),
        };
        used > max
    });
    end.map_or(text, |(at, _)| &text[..at])
}

/// 最多留 `max` 个字节，不切开一个字。
pub fn within(text: &str, max: usize) -> &str {
    &text[..text.floor_char_boundary(max)]
}

/// 交得怎么样。
pub enum Outcome {
    /// 交给系统了；它可能还活着等人点。
    Shown(Running),
    /// 没交成：起不来，或者没说交到了就退了。
    Refused,
    /// 到时一个准信都没有，结束了。
    Silent,
}

/// 起了的那个程序：收尸的线程和要结束它的共用。
#[derive(Clone)]
pub struct Running(Arc<Mutex<Child>>);

impl Running {
    /// 退了没有（退了的顺手收尸）。
    fn exited(&self) -> bool {
        let mut child = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        !matches!(child.try_wait(), Ok(None))
    }

    /// 结束它、收尸；已经退了的什么都不做。
    fn end(&self) {
        let mut child = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        drop(child.kill());
        drop(child.wait());
    }
}

/// 交给 `program`，最多等 `limit`。在后台线程里叫。
pub fn deliver(program: &Path, json: Vec<u8>, limit: Duration) -> Outcome {
    if !crate::notify::system::guard(&program.to_string_lossy()) {
        return Outcome::Refused;
    }
    let mut command = Command::new(program);
    command
        .arg("--notify")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    // 自己的进程组：关掉终端窗口、按 Ctrl+C 不带走还在等人点的。
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    let Ok(mut child) = command.spawn() else {
        return Outcome::Refused;
    };
    let pipes = child.stdin.take().zip(child.stdout.take());
    let running = Running(Arc::new(Mutex::new(child)));
    let Some((stdin, stdout)) = pipes else {
        running.end();
        return Outcome::Refused;
    };
    let (say, said) = channel();
    let watched = running.clone();
    // 写和读都可能卡住（它不读、不说），放在另一个线程里；这个线程跟到它退出，替它收尸。
    let watcher = std::thread::Builder::new()
        .name("notify-app".into())
        .spawn(move || {
            let mut stdout = BufReader::new(stdout);
            let shown = talk(stdin, &mut stdout, &json);
            if say.send(shown).is_ok() && shown {
                follow(stdout, &watched);
            }
        });
    if watcher.is_err() {
        running.end();
        return Outcome::Refused;
    }
    match said.recv_timeout(limit) {
        Ok(true) => Outcome::Shown(running),
        Ok(false) => {
            running.end();
            Outcome::Refused
        }
        Err(_) => {
            running.end();
            // 刚好在到时那一下说了的算交到了，不弹第二遍。
            if said.recv_timeout(LAST_WORD) == Ok(true) {
                Outcome::Shown(running)
            } else {
                Outcome::Silent
            }
        }
    }
}

/// 写给它那一份、关掉，等它说一行 `shown`；没说就关了标准输出的是 `false`。
fn talk(mut stdin: ChildStdin, stdout: &mut BufReader<ChildStdout>, json: &[u8]) -> bool {
    // 没读完就退了的写不进去：交没交到照它说的算，不照这里。
    drop(stdin.write_all(json));
    drop(stdin);
    let mut line = Vec::new();
    loop {
        line.clear();
        match stdout.by_ref().take(LINE_MAX).read_until(b'\n', &mut line) {
            Ok(0) | Err(_) => return false,
            Ok(_) if line.trim_ascii() == b"shown" => return true,
            Ok(_) => {}
        }
    }
}

/// 交到了以后跟到它退出：标准输出关了就是退了，收尸。
fn follow(mut stdout: BufReader<ChildStdout>, running: &Running) {
    // 读出错同样是没有再读的了。
    drop(std::io::copy(&mut stdout, &mut std::io::sink()));
    while !running.exited() {
        std::thread::sleep(REAP);
    }
}

/// 交到了、还在等人点的那几个。一个都不结束：结束了点通知就没人接；界面退出以后它们照样活着。
pub struct Lingering {
    running: Vec<Running>,
    limit: usize,
}

impl Lingering {
    pub fn new(limit: usize) -> Self {
        Self {
            running: Vec::new(),
            limit,
        }
    }

    pub fn keep(&mut self, running: Running) {
        self.running.push(running);
    }

    /// 还活着的满了：先别再起。
    pub fn full(&mut self) -> bool {
        self.running.retain(|r| !r.exited());
        self.running.len() >= self.limit
    }
}

#[cfg(test)]
mod tests {
    use super::{REQUEST_MAX, Request};
    use std::path::Path;

    fn json(request: Request<'_>) -> serde_json::Value {
        serde_json::from_slice(&request.encode().unwrap()).unwrap()
    }

    #[test]
    fn the_request_is_the_agreed_shape() {
        let picture = std::env::temp_dir().join("头像.png");
        let title = "说\"好\"\\ 小美";
        let body = "第一行\n第二行 🎉";
        let request = Request::new(
            (title, body),
            Some(&picture),
            Some("com.apple.Terminal"),
            "miyu-1-1",
        );
        assert_eq!(
            json(request),
            serde_json::json!({
                "v": 1, "title": title, "body": body, "image": picture.to_str(),
                "activate": "com.apple.Terminal", "tag": "miyu-1-1",
            })
        );
        // 没有的写成 null，不是不写。
        let bare = json(Request::new(("Miyu", "回答完了"), None, None, "t"));
        assert!(bare["image"].is_null() && bare["activate"].is_null());
        assert_eq!(bare.as_object().unwrap().len(), 6);
    }

    #[test]
    fn a_bad_activate_or_a_relative_picture_becomes_null() {
        for bad in ["", "a b", "a;b", "com.x\n", "应用", "../x", "a_b"] {
            let request = Request::new(("t", "b"), Some(Path::new("头像.png")), Some(bad), "t");
            let value = json(request);
            assert!(value["activate"].is_null(), "{bad:?}");
            assert!(value["image"].is_null());
        }
        let fine = Request::new(("t", "b"), None, Some("com.mitchellh.ghostty-2"), "t");
        assert_eq!(json(fine)["activate"], "com.mitchellh.ghostty-2");
    }

    /// 太大的截短到上限以内，不切开一个字；换行、引号写成 JSON 会变长，也算在里面。
    #[test]
    fn a_huge_notice_is_cut_to_the_limit() {
        for piece in ["好", "🎉", "\n\"", "\u{1}"] {
            let long = piece.repeat(REQUEST_MAX);
            let bytes = Request::new(("标题", &long), None, None, "t").encode();
            let bytes = bytes.unwrap();
            // 写成 JSON 最长的一个字 6 个字节：截得刚好，没有多截。
            assert!(
                (REQUEST_MAX - 11..=REQUEST_MAX).contains(&bytes.len()),
                "{piece:?}"
            );
            let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            assert!(long.starts_with(value["body"].as_str().unwrap()));
            assert_eq!(value["title"], "标题");
        }
        for piece in ["标", "\u{1}", "\\"] {
            let long = piece.repeat(REQUEST_MAX);
            let both = Request::new((&long, &long), None, None, "t").encode();
            let value: serde_json::Value = serde_json::from_slice(&both.unwrap()).unwrap();
            for part in ["title", "body"] {
                let kept = value[part].as_str().unwrap();
                assert!(kept.len() > 5_000 && long.starts_with(kept), "{part}");
            }
        }
    }
}
