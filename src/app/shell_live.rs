//! 人用 `!` 打的命令跑着时的输出（蓝图 `tui.md`「人自己跑命令 `!`」第 4 条，2026-12-06 主人：「`!` 运行命令要有一块持续刷新的
//! 输出预览」）：正在看的会话里还没跑完的那几条，照核心的 `shell.output`（形状同 `job.output`）头一次要最后几行，之后照
//! `size` 带 `after`、`wait` 接着读，长了核心才答，不定时去问（同后台命令的 `output.rs`）。跑完了核心删掉那一份、回
//! `unknown_shell`，结果照 `shell.ran` 定稿；旧核心不认这个方法的，同样不再读、照旧只转圈。

use super::App;
use crate::core::{Command, JobOutput, OutputRead};

impl App {
    /// 正在看的会话里还在跑的 `!` 命令：上一次读的回来了的，接着读（照 [`next`]）。
    pub(super) fn poll_shell(&mut self) {
        let Some(session) = self.talk.transcript.session.clone() else {
            return;
        };
        let rows = self.config.layout.output.panel_rows;
        let mut reads = Vec::new();
        for entry in &mut self.talk.transcript.entries {
            let (Some(seq), Some(shell)) = (entry.seq, entry.shell.as_mut()) else {
                continue;
            };
            if shell.ran.is_some() || shell.reading || shell.unreadable {
                continue;
            }
            shell.reading = true;
            reads.push((seq, next(shell.live.as_ref(), rows)));
        }
        for (message, read) in reads {
            let session = session.clone();
            self.link.core.send(Command::ShellOutput {
                session,
                message,
                read,
            });
        }
    }

    /// 核心交回了一条 `!` 命令的输出：接在已有的后面（只留最后几行）；读不了的不再读。再看要不要接着读。
    pub(super) fn took_shell_output(
        &mut self,
        session: &str,
        message: u64,
        output: Option<JobOutput>,
        after: bool,
    ) {
        let keep = self.config.layout.output.panel_rows;
        let Some((transcript, _)) = self.slot(session) else {
            return;
        };
        let Some(shell) = transcript
            .entries
            .iter_mut()
            .rev()
            .find(|e| e.seq == Some(message))
            .and_then(|e| e.shell.as_mut())
        else {
            return;
        };
        shell.reading = false;
        match output {
            None => shell.unreadable = true,
            Some(output) => {
                // 不交 `size` 的接不上，不再读（不然一遍遍要最后几行）；跑完了的也不再读，等 `shell.ran`。
                shell.unreadable = output.size.is_none() || !output.running;
                shell.live = Some(match (after, shell.live.take()) {
                    (true, Some(mut had)) => {
                        had.append(&output, keep);
                        had
                    }
                    _ => output,
                });
            }
        }
        self.poll_shell();
    }
}

/// 下一次怎么读：头一次要最后 `rows` 行；之后照 `size` 接着读，上一段后面还有的当场接着要，不然等长了再答。
pub(super) fn next(live: Option<&JobOutput>, rows: usize) -> OutputRead {
    match live.and_then(|o| o.size.map(|size| (size, o.more))) {
        Some((size, more)) => OutputRead::After { size, wait: !more },
        None => OutputRead::Tail(rows),
    }
}

#[cfg(test)]
mod tests {
    use super::next;
    use crate::core::{JobOutput, OutputRead};

    #[test]
    fn the_first_read_asks_for_the_tail_then_it_follows_the_size() {
        assert_eq!(next(None, 8), OutputRead::Tail(8));
        let mut live = JobOutput {
            size: Some(120),
            ..JobOutput::default()
        };
        assert_eq!(
            next(Some(&live), 8),
            OutputRead::After {
                size: 120,
                wait: true
            },
            "没有更多的：等长了再答"
        );
        live.more = true;
        assert_eq!(
            next(Some(&live), 8),
            OutputRead::After {
                size: 120,
                wait: false
            },
            "后面还有没交的：当场接着要"
        );
    }
}
