//! 了结以后正文里留什么（蓝图「确认和提问的抽屉」第 7 条），和抽屉、「确认」页共用的几样写法：
//! 一道的回答写成一句、确认的问题行。

use super::{Answer, Ask, Decision, Drawer, Outcome, Texts};

/// 提问答了，一道的一问一答：问题原文、回答（`ui/answered_rows.rs` 画成问题一行暗色、下面「→ 回答」）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exchange {
    /// 问题原文，不写短名（2026-12-07 主人经 LiteMiyu 转来：「提问，选择了回答之后显示的不是问题和回答」，原来写短名
    /// `header`，问的那一整句没了，只剩「规则范围 → 不写」）；问题是空的才退回短名。
    pub question: String,
    /// 回答：选的用「、」接，自己写的照原样分行（不再挤成一行加 `↵`），补充接在后面 `（补充：…）`；没答的 `未回答`。
    pub answer: String,
}

/// 了结以后留什么。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Report {
    /// 提问答了：一道一问一答（第 6 条）。只是给人看的那一块，交给核心的回答不变。
    Answers(Vec<Exchange>),
    /// 不允许：红 `✗` 一行、点开看的全文。理由有几行的，那一行只写第一行接「…」，全文点开看（2026-10-22 项目主人：
    /// 换行写成一串「↵」露在那一行里）；只有一行的全文是空的。
    Denied(String, String),
    /// 什么都不留：允许了、取消了（取消一定顺带打断这一轮，那一步的结果和「已中断」已经说了，2026-10-11 项目主人）。
    Nothing,
}

impl Drawer {
    /// 了结以后留什么。
    pub fn report(&self, outcome: &Outcome, texts: &Texts) -> Report {
        match outcome {
            Outcome::Answered(a) => {
                // 照问的几道排（N 数真的问题个数）：核心记下的回答比问题少的，少的那几道写未回答。
                let asked = match &self.ask {
                    Ask::Questions(qs) => qs.len(),
                    Ask::Approval(_) => a.answers.len(),
                };
                let none = Answer::default();
                let pairs = (0..asked).map(|p| {
                    let answer = a.answers.get(p).unwrap_or(&none);
                    let mut said = if empty(answer) {
                        texts.unanswered.clone()
                    } else {
                        spoken(answer, |text| text.trim().to_string())
                    };
                    if let Some(notes) = &answer.notes {
                        said.push_str(&texts.notes_suffix.replace("{notes}", &inline(notes)));
                    }
                    let question = self
                        .question_at(p)
                        .map(|q| q.question.trim())
                        .filter(|q| !q.is_empty())
                        .map_or_else(|| self.label(p), str::to_string);
                    Exchange {
                        question,
                        answer: said,
                    }
                });
                Report::Answers(pairs.collect())
            }
            Outcome::Cancelled => Report::Nothing,
            Outcome::Decided(d) if d.decision != Decision::Deny => Report::Nothing,
            Outcome::Decided(d) => match with_images(d.reason.as_deref(), &d.files).as_deref() {
                Some(reason) if !reason.is_empty() => {
                    let mut lines = reason.lines();
                    let first = lines.next().unwrap_or_default().trim_end();
                    let more = lines.next().is_some();
                    let head = if more {
                        format!("{first} {}", crate::sheet::ellipsis())
                    } else {
                        first.to_string()
                    };
                    let full = if more {
                        reason.to_string()
                    } else {
                        String::new()
                    };
                    Report::Denied(texts.denied_with.replace("{reason}", &head), full)
                }
                _ => Report::Denied(texts.decisions[1].clone(), String::new()),
            },
        }
    }

    /// 确认的问题行：「运行一条命令」这类，照 `access` 找（第 3 条）。
    pub fn title(&self, texts: &Texts) -> String {
        let Ask::Approval(a) = &self.ask else {
            return String::new();
        };
        // 跑命令的：她写的短标题当问题行（2026-10-07 项目主人：不写「要用 shell」）。
        if let Some((Some(title), _)) = &self.command {
            return title.clone();
        }
        // 包的守卫在问（核心 HK-1）：哪个包的守卫、要调哪件工具；守卫的话写在下面（`ui/drawer`）。
        if let Some((package, tool)) = self.guard_asked() {
            return texts
                .guard
                .replace("{package}", &package)
                .replace("{tool}", &tool);
        }
        // 装、卸软件包，打开扩展的：「安装 weather 1.2.0」这类（`package.rs`）。
        if let Some(plan) = self.package_plan(texts) {
            return plan.title;
        }
        let tool = a.detail.as_ref().and_then(|d| d.tool.as_deref());
        let template = texts.access.get(&a.access).unwrap_or(&texts.access_other);
        template.replace("{tool}", tool.unwrap_or(&a.access))
    }

    /// 包的守卫要人确认的（核心 HK-1，`detail.guard`）：包编号、要调的工具；别的是 `None`。
    pub fn guard_asked(&self) -> Option<(String, String)> {
        let Ask::Approval(a) = &self.ask else {
            return None;
        };
        let detail = a.detail.as_ref()?;
        let package = detail.guard.clone()?;
        Some((package, detail.tool.clone().unwrap_or_default()))
    }

    /// 守卫给人看的话（核心 HK-1 的 `detail.reason`）：照原样；没有的是 `None`。
    pub fn guard_reason(&self) -> Option<&str> {
        let Ask::Approval(a) = &self.ask else {
            return None;
        };
        let detail = a.detail.as_ref()?;
        detail.guard.as_ref()?;
        detail.reason.as_deref().filter(|r| !r.trim().is_empty())
    }

    /// 装、卸软件包，打开扩展的确认写成的样子（核心 F-10 下，`package.rs`）；别的确认、提问没有。
    pub fn package_plan(&self, texts: &Texts) -> Option<super::Plan> {
        let Ask::Approval(a) = &self.ask else {
            return None;
        };
        super::package::plan(a.detail.as_ref()?, &texts.package)
    }
}

/// 什么都没答（补充不算）。
/// 拒绝的理由接上贴的图的块（`[图片 1]`），都没有的是 `None`。
fn with_images(reason: Option<&str>, files: &[super::Pasted]) -> Option<String> {
    let mut text = reason.map(str::trim).unwrap_or_default().to_string();
    for file in files {
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(&file.label);
    }
    (!text.is_empty()).then_some(text)
}

fn empty(answer: &Answer) -> bool {
    answer.picked.is_empty() && answer.text.is_none() && answer.files.is_empty()
}

/// 一道的回答写成一句：选了的用「、」接起来，再接自己写的话（换行写成 `↵`，「确认」页一道一行用）。
pub fn said(answer: &Answer) -> String {
    spoken(answer, inline)
}

/// 一道的回答：选了的用「、」接起来，再接自己写的话（`text` 定怎么写：一行的 `↵`，还是照原样分行）。
fn spoken(answer: &Answer, text: impl Fn(&str) -> String) -> String {
    let mut parts = answer.picked.clone();
    parts.extend(answer.text.as_deref().map(text));
    let mut said = parts.join("、");
    // 贴的图接在后面写块上的字（`[图片 1]`）。
    for file in &answer.files {
        if !said.is_empty() {
            said.push(' ');
        }
        said.push_str(&file.label);
    }
    said
}

/// 写成一行：换行写成 `↵`（照旧版；记号照主题的 `marks.enter`）。
pub fn inline(text: &str) -> String {
    text.trim()
        .replace(['\r', '\n'], &crate::sheet::mark(|m| &m.enter))
}
