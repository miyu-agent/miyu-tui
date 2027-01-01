//! 恢复命令（蓝图 `tui.md`「系统通知」第 11 条，issue #545）：照公开的 Program Resume Protocol（OSC 7577）告诉终端怎么回到现在
//! 这个主会话，终端重启以后照它跑。认得的终端在环境变量里给一个令牌，每一句拿它签名；没有令牌的什么都不写。

use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use sha2::{Digest, Sha256};

use super::resume_command::resume_command;

/// 终端给的令牌。只用来签名，不写进日志；这个终端里另起的程序不传（`editor.rs`），免得它们替这里登记别的命令。
pub const TOKEN: &str = "OSC7577_TOKEN";

/// 写给终端的恢复命令：主会话变了才写。
pub struct ProgramResume {
    token: String,
    /// 恢复命令打头的那几个，后面接 `--resume <编号>`。
    command: Vec<String>,
    session: Option<String>,
}

impl ProgramResume {
    /// 照环境变量认：给了令牌、恢复命令在 `PATH` 上找得到的才有。
    pub fn detect(var: &impl Fn(&str) -> Option<String>) -> Option<Self> {
        Some(Self {
            token: var(TOKEN).filter(|token| !token.is_empty())?,
            command: resume_command(var)?,
            session: None,
        })
    }

    /// 主会话变了：交回新的恢复命令；没有会话的（空会话的首页）清掉原来的。
    pub fn session(&mut self, session: Option<&str>) -> Option<String> {
        if self.session.as_deref() == session {
            return None;
        }
        self.session = session.map(str::to_string);
        Some(self.again().unwrap_or_else(|| self.clear()))
    }

    /// 现在这一句再写一遍（终端让出去过，里面跑的程序可能换掉了它）。签名带时刻，过了 60 秒终端就不认，所以每次现做。
    pub fn again(&self) -> Option<String> {
        let session = self.session.as_deref()?;
        let words = self.command.iter().map(String::as_str);
        let argv: Vec<String> = words
            .chain(["--resume", session])
            .map(|word| STANDARD.encode(word))
            .collect();
        Some(self.sequence(&format!("argv={}", argv.join(","))))
    }

    /// 清掉：人退出了，不用再回来。
    pub fn clear(&self) -> String {
        self.sequence("clear=1")
    }

    fn sequence(&self, action: &str) -> String {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_secs());
        let body = format!("pid={}:time={now}:{action}", std::process::id());
        format!("\x1b]7577;{}\x1b\\", signed(&body, &self.token))
    }
}

/// 接上签名：`<这一句>:<令牌>` 的 SHA-256，写成小写十六进制。
fn signed(body: &str, token: &str) -> String {
    let mac: String = Sha256::digest(format!("{body}:{token}"))
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("{body}:mac={mac}")
}

#[cfg(test)]
mod tests {
    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;

    use super::{ProgramResume, signed};

    /// 协议公布的样例。
    #[test]
    fn the_signature_matches_the_published_examples() {
        for (body, mac) in [
            (
                "pid=74877:time=1795543200:clear=1",
                "c30603369f98fef581a4098be889175b0c74f0641e49f8b25f4326cb38f97c93",
            ),
            (
                "pid=90412:time=1795543200:argv=cmVzdW1lLXdyYXA=,c3No,ZGV2Ym94",
                "e76149d0ba54a83570ffab0583867dacdfa23928ba9d18604f0badea88b62b65",
            ),
        ] {
            assert_eq!(
                signed(body, "dummy-token-replace-me"),
                format!("{body}:mac={mac}")
            );
        }
    }

    /// 一句里动作那一格：`argv` 拆成原来的字，`clear=1` 照原样。
    fn action(sequence: &str) -> String {
        let body = sequence
            .strip_prefix("\x1b]7577;")
            .and_then(|rest| rest.strip_suffix("\x1b\\"))
            .unwrap();
        let fields: Vec<&str> = body.split(':').collect();
        assert_eq!(fields[0], format!("pid={}", std::process::id()));
        assert!(fields[1].starts_with("time=") && fields[3].starts_with("mac="));
        match fields[2].strip_prefix("argv=") {
            Some(argv) => argv
                .split(',')
                .map(|word| String::from_utf8(STANDARD.decode(word).unwrap()).unwrap())
                .collect::<Vec<_>>()
                .join(" "),
            None => fields[2].to_string(),
        }
    }

    #[test]
    fn it_follows_the_main_session_and_clears_without_one() {
        let mut resume = ProgramResume {
            token: "secret".into(),
            command: vec!["miyu".into(), "tui".into()],
            session: None,
        };
        assert_eq!(resume.session(None), None, "一开始就没有会话，没什么可清");
        let first = resume.session(Some("first")).unwrap();
        assert_eq!(action(&first), "miyu tui --resume first");
        assert!(!first.contains("secret"), "令牌不写出去");
        assert_eq!(resume.session(Some("first")), None, "没变的不写");
        let second = resume.session(Some("second")).unwrap();
        assert_eq!(action(&second), "miyu tui --resume second");
        assert_eq!(
            resume.again().as_deref().map(action).as_deref(),
            Some("miyu tui --resume second")
        );
        let none = resume.session(None).unwrap();
        assert_eq!(action(&none), "clear=1", "/new 清掉原来的");
        assert_eq!(resume.again(), None);
    }

    #[test]
    fn without_a_token_there_is_nothing_to_write() {
        for token in [None, Some("")] {
            let var = |name: &str| (name == super::TOKEN).then_some(token?.to_string());
            assert!(ProgramResume::detect(&var).is_none());
        }
    }
}
