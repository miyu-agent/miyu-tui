//! 会话（蓝图 `app.md` 的 `talk` 块）：正在看的会话和它的任务表，停放着的会话、切进子会话前的主会话、`/new` 以后
//! 还在跑的旧会话、切过去还在补发的那个，最近发出去的一句、打断以后要退回的，确认和提问的抽屉，新会话要选的人格
//! 和预设。

use super::{Unsent, new_session, sessions, takeback};
use crate::core::{Bill, Usage};
use crate::drawer::Drawers;
use crate::jobs::Board;
use crate::transcript::Transcript;

/// 会话。
pub struct Talk {
    /// 还没开会话：照选了的人格、预设预览的上下文，用了多少、窗口（核心 CX-1 下，底栏写，`context_box.rs`）。
    pub preview: Option<(u64, Option<u64>)>,
    /// 核心换算好的整棵会话树的合计（`usage.query` 带 `tree`，`bill_refresh.rs`）：哪个会话的、那一份账。原币种和这边一笔笔
    /// 加的对得上时，[`Talk::bill_total`] 照它写一个数。
    pub tree_bill: Option<(String, Bill)>,
    /// 会话：正文、在不在跑、用量。
    pub transcript: Transcript,
    /// 后台任务表。
    pub board: Board,
    /// 停放着的会话：切进子会话时的主会话、子代理的会话、`/new` 以后还有任务在跑的旧会话（`sessions.rs`）。
    pub parked: sessions::Lot,
    /// 切进了子会话：主会话的编号（它停放着）；看着主会话是 `None`。
    pub home: Option<String>,
    /// `/new` 以后还有任务在跑、照样订阅着的旧会话：任务都报完了退订。
    pub left: Vec<String>,
    /// 切过去、还在补发的会话，和原来那个要不要接着订阅：补完了再换上来（`switch.rs`）。
    pub opening: Option<(String, bool)>,
    /// 上次交回的会话列表：再开框先照它画（`switch.rs`）。
    pub sessions_seen: Option<Vec<crate::core::SessionInfo>>,
    /// 列进来的场所会话的组名（核心 VL-1）：包编号 → `package.list` 的 `connection.sessions`（`packages.rs` 记，会话列表照它写）。
    pub listed_groups: std::collections::HashMap<String, String>,
    /// 在后台做完了、还没切过去看的会话（`unseen.rs`）：侧边栏「最近会话」画圆点。
    pub unseen: std::collections::HashSet<String>,
    /// 发了删除、核心还没推来「删掉了」的会话：这之间推来的它们的变化不要（会把删了的又加回列表，「会话列表」第 2 条）。
    pub(super) deleting: crate::core::DeletingSessions,
    /// 最近发出去的一句：没发出去时撤回来（`redo.rs`）。
    pub(super) unsent: Option<Unsent>,
    /// 前缀要变时核心给的改了的文件（`prefix_ask.rs`）：框开着时有。
    pub prefix_ask: Option<super::prefix_ask::PrefixAsk>,
    /// Ctrl+C 打断时要退回排着的话，走到哪一步了（`takeback.rs`）。
    pub takeback: Option<takeback::Takeback>,
    /// 核心推来的确认、提问：问过的、了结过的（`asking.rs`）。
    pub asks: crate::drawer::Asks,
    /// 确认和提问的抽屉：现在这一个和排着的（蓝图「确认和提问的抽屉」）。
    pub drawers: Drawers,
    /// 这一次提前压已经弹过「已触发上下文压缩」（`updates.rs`）。
    pub compaction_announced: bool,
    /// 还没开会话时 `/workspace` 换的、验过的目录：新会话开在这里（`workspace.rs`）。
    pub workspace_pending: Option<String>,
    /// 新会话要选的人格（`new_session.rs`）。
    pub persona: new_session::Pick,
    /// 新会话要选的预设。
    pub preset: new_session::Pick,
    /// 新会话照配置开局的那一级（`permission.start_read_only`，`head_settings.rs` 读；不只读就是完全放开）：首页照它画。
    pub default_level: crate::core::Level,
    /// 这一回的首页上按过 Tab：照按的画，配置再读到也不盖（按的那一级记在核心那头，开会话时补发）。
    pub level_picked: bool,
    /// 人打的 `/dream` 正在整理（`dream.rs`，蓝图「整理记忆」）。
    pub dream: Option<crate::dream::Dream>,
    /// 会话一时读不了，等着再试的（`unread.rs`）。
    pub(super) reread: Option<super::unread::Reread>,
    /// 配置的压缩触发线（`compaction.line`，窗口的百分之几，核心 CT-1）：`/compact-line` 说「跟着设置」时写；还没读到是 `None`。
    pub compaction_line: Option<u64>,
    /// `/compact-line` 等着回应的那一次：换成多少，`None` 是回到跟着配置（`compact_line.rs`）。
    pub(super) compaction_asked: Option<Option<u64>>,
}

impl Talk {
    /// 子代理状态行照的那份任务表：主会话的（切进了子会话的是停放着的主会话的）。
    pub fn tree(&self) -> &Board {
        match &self.home {
            Some(main) => self.parked.get(main).map_or(&self.board, |p| &p.board),
            None => &self.board,
        }
    }

    /// 子代理状态行列的子代理，照树（`jobs/tree.rs`，「切进子会话」第 6 条）：主会话派的在跑的；切进了子会话的，从主会话到它
    /// 这一路展开，路上每个会话派的挂在它底下（报完了的这一路上的也留着，第 5 条）。
    pub fn listed_agents(&self) -> Vec<crate::jobs::tree::Row<'_>> {
        let Some(main) = self.home.as_deref().or(self.transcript.session.as_deref()) else {
            return Vec::new();
        };
        let path = self.agent_path();
        let board = |s: &str| self.board_of(s);
        crate::jobs::tree::rows(main, &path, &board)
    }

    /// 从主会话派的那一个往下到正在看的会话的一路；看着主会话是空的。
    fn agent_path(&self) -> Vec<String> {
        let (Some(main), Some(viewing)) = (self.home.as_deref(), self.viewing()) else {
            return Vec::new();
        };
        let parent = |child: &str| self.parent_of(child);
        crate::jobs::tree::path_to(main, viewing, &parent)
    }

    /// 一个会话的任务表：正在看的，停放着的。
    fn board_of(&self, session: &str) -> Option<&Board> {
        if self.transcript.session.as_deref() == Some(session) {
            Some(&self.board)
        } else {
            self.parked.get(session).map(|p| &p.board)
        }
    }

    /// 子会话 `child` 是哪个会话派的（在谁的任务表里）。
    fn parent_of(&self, child: &str) -> Option<String> {
        let owns = |board: &Board| {
            board
                .jobs
                .iter()
                .any(|j| j.session.as_deref() == Some(child))
        };
        if owns(&self.board) {
            return self.transcript.session.clone();
        }
        self.parked
            .iter()
            .find(|(_, p)| owns(&p.board))
            .map(|(session, _)| session.clone())
    }

    /// 正在看的会话是转不了的存档：会话列表里那一项带 `archived`（排期第 38 条），而且是列进来的通讯平台会话（`listed_by`）。
    /// 本机的存档照普通会话（2026-12-22 主人：迁移过来的会话直接能接着聊，不用按钮）：人一发话核心先把它转成普通会话
    /// （核心 ARC-2），列表那一项随后不再带 `archived`；通讯平台的存档核心照旧回 `archived`，输入框照旧写「这是存档」。
    pub fn archived(&self) -> bool {
        self.viewing_info()
            .is_some_and(|s| s.archived && s.listed_by.is_some())
    }

    /// `session` 是列进来的场所会话（核心 VL-1 的 `listed_by`，能操作的也算）：不替它弹通知。
    pub fn listed(&self, session: &str) -> bool {
        self.listed_info(session).is_some()
    }

    /// `session` 只能看：列进来、又不是人能直接操作的那个（[`crate::core::SessionInfo::view_only`]）。
    pub fn view_only_session(&self, session: &str) -> bool {
        self.listed_info(session)
            .is_some_and(crate::core::SessionInfo::view_only)
    }

    /// 会话列表里 `session` 那一项，是列进来的场所会话才有。
    fn listed_info(&self, session: &str) -> Option<&crate::core::SessionInfo> {
        self.sessions_seen
            .iter()
            .flatten()
            .find(|s| s.session == session && s.listed_by.is_some())
    }

    /// 正在看的是列进来的场所会话（能操作的也算）：一轮结束、在问不弹通知。
    pub fn viewing_listed(&self) -> bool {
        let session = self.transcript.session.as_deref();
        session.is_some_and(|s| self.listed(s))
    }

    /// 正在看的只能看：输入框空着写「这个会话只能看」。
    pub fn view_only(&self) -> bool {
        let session = self.transcript.session.as_deref();
        session.is_some_and(|s| self.view_only_session(s))
    }

    /// 会话列表里正在看的那一项。
    fn viewing_info(&self) -> Option<&crate::core::SessionInfo> {
        let session = self.transcript.session.as_deref()?;
        self.sessions_seen
            .iter()
            .flatten()
            .find(|s| s.session == session)
    }

    /// 正在看的子会话的子代理叫什么（输入框右上角写，「切进子会话」第 2 条；没起名字的「子代理 N」，`jobs/name.rs`）；
    /// 看着主会话是 `None`。
    pub fn viewing_agent(&self) -> Option<crate::jobs::AgentName<'_>> {
        self.viewing().and_then(|child| self.agent_named(child))
    }

    /// 子会话 `child` 的子代理叫什么（在哪个会话的任务表里都找：N 照派它的那个会话的任务表数）。
    pub(super) fn agent_named(&self, child: &str) -> Option<crate::jobs::AgentName<'_>> {
        self.boards().find_map(|b| b.agent_named(child))
    }

    /// 正在看的这棵会话树：主会话和它派出去的子代理（一层层往下，照任务表）。别的会话问的不弹（「确认和提问的抽屉」第 10 条）。
    pub(super) fn family(&self) -> Vec<String> {
        let Some(main) = self.main_session() else {
            return Vec::new();
        };
        let board_of = |s: &str| {
            if self.transcript.session.as_deref() == Some(s) {
                Some(&self.board)
            } else {
                self.parked.get(s).map(|p| &p.board)
            }
        };
        let mut family = vec![main];
        let mut at = 0;
        while at < family.len() {
            if let Some(board) = board_of(&family[at].clone()) {
                for child in board.jobs.iter().filter_map(|j| j.session.clone()) {
                    if !family.contains(&child) {
                        family.push(child);
                    }
                }
            }
            at += 1;
        }
        family
    }

    /// 每一份任务表：正在看的、停放着的。
    pub(super) fn boards(&self) -> impl Iterator<Item = &Board> {
        std::iter::once(&self.board).chain(self.parked.values().map(|p| &p.board))
    }

    /// 子会话 `child` 自己又派了几个在跑的子代理（状态行里写「（+N）」）。
    pub fn nested_agents(&self, child: &str) -> usize {
        if self.transcript.session.as_deref() == Some(child) {
            return self.board.agents().len();
        }
        self.parked.get(child).map_or(0, |p| p.board.agents().len())
    }

    /// 正在看的会话连同它派出去的子代理（一层层往下）一共用了多少：框下面那一行、侧边栏写（2026-09-30 项目主人：
    /// 子代理用的也算进主会话）。子代理的照它停放着的正文，订阅上以前用的看不到。
    pub fn usage_total(&self) -> Usage {
        super::sessions::notes::tree_usage(self.transcript.total, &self.board, &self.parked)
    }

    /// 花了多少：连同子代理的，和 [`Talk::usage_total`] 一个算法（蓝图「配置与模型」第 5 条）。核心换算好的那一份还对得上
    /// 这边一笔笔加的原币种的，照它（一个数）；对不上的（又来了钱、换了会话）照这边加的，别的币种接在后面。
    pub fn bill_total(&self) -> Bill {
        let raw = self.bill_raw();
        match &self.tree_bill {
            Some((session, converted))
                if self.transcript.session.as_deref() == Some(session.as_str())
                    && converted.same_amounts(&raw) =>
            {
                converted.clone()
            }
            _ => raw,
        }
    }

    /// 这边一笔笔加的：正在看的会话连同子代理的，原币种。
    pub fn bill_raw(&self) -> Bill {
        super::sessions::notes::tree_bill(&self.transcript.bill, &self.board, &self.parked)
    }

    /// 正在看的子会话；看着主会话是 `None`。
    pub fn viewing(&self) -> Option<&str> {
        self.home.as_ref().and(self.transcript.session.as_deref())
    }

    /// 侧边栏「最近会话」里当前这一行（排期第 64 条）：看着主会话的照它（连同标题）；切进了子会话的照主会话（子会话不列，
    /// 原来把子会话当成「还没进列表的」插到了第一行），主会话的标题照列表里的写。
    pub fn listed_current(&self) -> Option<(&str, Option<&str>)> {
        match self.home.as_deref() {
            Some(main) => Some((main, None)),
            None => self
                .transcript
                .session
                .as_deref()
                .map(|id| (id, self.transcript.title.as_deref())),
        }
    }

    /// 主会话：切进了子会话的是停放着的那个。
    pub fn main_session(&self) -> Option<String> {
        self.home
            .clone()
            .or_else(|| self.transcript.session.clone())
    }

    /// 这个会话还忙着：有一轮在跑，或者还有任务没报完（第 4 条）。
    pub(super) fn busy_here(&self) -> bool {
        self.board.busy() || self.transcript.running.is_some()
    }

    /// 在补发的是不是 `session`。
    pub(super) fn opening(&self, session: &str) -> bool {
        self.opening.as_ref().is_some_and(|(s, _)| s == session)
    }

    /// 是首页：正文里一条都没有，也没在回答（`tui.md`「空会话的首页」第 1 条）。
    pub fn blank(&self) -> bool {
        // 人打的 `/dream` 在整理的不算：那一块画在正文末尾（「整理记忆」第 2 条），首页打的也要换到正文。
        self.transcript.entries.is_empty()
            && self.transcript.running.is_none()
            && self.dream.is_none()
    }
}
