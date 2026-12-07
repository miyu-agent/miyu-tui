//! 子代理叫什么（蓝图 `tui.md`「后台命令、子代理和侧边栏」第 6 条，2026-12-07 真窗口复验：没起名字的那一行只有一个「○」，
//! 网页已经写「子代理 17」）。照网页 `lib/jobs.js` 的 `agentName`：起了名字的照它的标题；没起的（标题空的、就是任务编号、
//! 就是会话编号）写「子代理 N」，N 是它在派它的那个会话的任务表里第几个派出去的子代理（从 1 起，后台命令不算）。
//! 状态行、输入框上边框、问你的抽屉、正文里结束的那一行、别处来的话、留言发给谁都照这一个规则。

use std::cmp::Ordering;

use super::{Board, Job, JobKind};

/// 一个子代理写成什么。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentName<'a> {
    /// 起了名字：标题去掉两头空白（整句话的照常写，截不截由画的一方定）。
    Titled(&'a str),
    /// 没起名字：第几个派出去的子代理。
    Nth(usize),
}

impl AgentName<'_> {
    /// 写出来的字：没起名字的照 `nth`（`text/<语言>.json` 的 `jobs.agent_nth`，「子代理 {n}」）。
    pub fn text(&self, nth: &str) -> String {
        match self {
            Self::Titled(title) => (*title).to_string(),
            Self::Nth(n) => nth.replace("{n}", &n.to_string()),
        }
    }
}

/// 子代理叫什么：`title` 是任务表里的标题，`job` 任务编号，`session` 它的会话，`n` 它是第几个派出去的子代理。
pub fn agent_name<'a>(title: &'a str, job: &str, session: Option<&str>, n: usize) -> AgentName<'a> {
    if is_placeholder(title, job, session) {
        AgentName::Nth(n)
    } else {
        AgentName::Titled(title.trim())
    }
}

/// 标题算不算没起名字：空的、就是任务编号（`j3`、`j2.1`）、就是会话编号（整个的、截过的 `01a2477c-5ca7…`、`01a2477c…`、
/// 不带横线的一长串十六进制；场所的支线没有标题时任务表里只有它）。
pub fn is_placeholder(title: &str, job: &str, session: Option<&str>) -> bool {
    let s = title.trim();
    if s.is_empty() || s == job || Some(s) == session || is_job_id(s) {
        return true;
    }
    let hex = |part: &str| part.chars().all(|c| c.is_ascii_hexdigit());
    let body = s.strip_suffix('…').unwrap_or(s);
    let mut parts = body.split('-');
    let head = parts.next().unwrap_or_default();
    let rest: Vec<&str> = parts.collect();
    let dashed = head.len() == 8
        && hex(head)
        && !rest.is_empty()
        && rest.iter().all(|p| (1..=12).contains(&p.len()) && hex(p));
    let cut = s.ends_with('…') && rest.is_empty() && head.len() == 8 && hex(head);
    let long = s.len() >= 24 && hex(s);
    dashed || cut || long
}

/// 任务编号的写法：`j2`、`j2.1`。
fn is_job_id(s: &str) -> bool {
    s.strip_prefix('j').is_some_and(|rest| {
        rest.split('.')
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
    })
}

/// 两个任务编号谁先派（`j2` < `j2.1` < `j10`）。
fn compare_jobs(a: &str, b: &str) -> Ordering {
    let parts = |s: &str| -> Vec<u64> {
        s[1..]
            .split('.')
            .map(|p| p.parse().unwrap_or(u64::MAX))
            .collect()
    };
    parts(a).cmp(&parts(b))
}

impl Board {
    /// 任务编号是 `job` 的子代理是这个会话第几个派出去的（从 1 起，后台命令不算）：两个都是任务编号的照编号比，不然照
    /// 进任务表的先后（场所的并行支线编号是会话编号，比不出先后）。不在这张表里的排在最后。
    pub fn agent_nth(&self, job: &str) -> usize {
        let at = self.jobs.iter().position(|j| j.job == job);
        let earlier = |(i, other): &(usize, &Job)| {
            if is_job_id(&other.job) && is_job_id(job) {
                compare_jobs(&other.job, job) == Ordering::Less
            } else {
                at.is_none_or(|at| *i < at)
            }
        };
        let agents = self.jobs.iter().enumerate();
        let agents = agents.filter(|(_, j)| j.kind == JobKind::Agent && j.job != job);
        agents.filter(earlier).count() + 1
    }

    /// 这张表里的子代理 `job` 叫什么。
    pub fn agent_name<'a>(&self, job: &'a Job) -> AgentName<'a> {
        let n = self.agent_nth(&job.job);
        agent_name(&job.title, &job.job, job.session.as_deref(), n)
    }

    /// 子会话 `session` 的那个子代理叫什么；不是这张表里的是 `None`。
    pub fn agent_named(&self, session: &str) -> Option<AgentName<'_>> {
        let job = self
            .jobs
            .iter()
            .find(|j| j.session.as_deref() == Some(session))?;
        Some(self.agent_name(job))
    }
}

#[cfg(test)]
mod tests;
