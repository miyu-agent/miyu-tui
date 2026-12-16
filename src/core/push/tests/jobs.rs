//! 后台任务、子代理、别处来的话（施工 7-1…7-10、核心 T-1 下）：工具结果的 `effects`、两种回报、空下来的会话。

use serde_json::json;

use super::{plain, read_mine};
use crate::core::push::Push;

#[test]
fn job_effects_reports_and_foreign_messages_are_read() {
    // 施工 7-1…7-10：工具结果的 effects 里是派出去的任务；两种回报；不是这个界面发的话单独认出来。
    use crate::core::push::{JobEnd, JobReason, JobStart, Sender};
    let result = json!({"seq": 9, "kind": "tool.result", "by": {"kind": "tool", "call_id": "call_1"},
        "body": {"call_id": "call_1", "status": "ok", "blocks": [{"type": "text", "text": "j2"}],
            "effects": [{"kind": "job.started", "job": "j2", "what": "agent", "title": "查文档",
                "session": "s-child"}, {"kind": "job.messaged", "job": "j1"}]}});
    let got = read_mine(&result);
    assert_eq!(
        got[0],
        Push::JobStarted(JobStart {
            call_id: "call_1".into(),
            job: "j2".into(),
            agent: true,
            title: "查文档".into(),
            session: Some("s-child".into()),
            foreground: false,
            fork: false,
        })
    );
    assert_eq!(got[1], Push::JobMessaged("j1".into()));
    assert!(matches!(got[2], Push::ToolResult { .. }), "工具结果照旧");
    let reported = json!({"seq": 10, "kind": "job.reported", "by": {"kind": "tool"},
        "body": {"job": "j1", "reason": "exited", "exit_code": 2, "duration_ms": 81234}});
    assert_eq!(
        read_mine(&reported),
        [
            Push::Reported(10),
            Push::JobEnded(JobEnd {
                job: "j1".into(),
                reason: JobReason::Finished,
                exit_code: Some(2),
                signal: None,
                duration_ms: Some(81234),
                text: String::new(),
            })
        ]
    );
    let child = json!({"seq": 11, "kind": "child.reported", "by": {"kind": "session", "id": "s-child"},
        "body": {"job": "j2", "session": "s-child", "reason": "undone", "text": "查到一半"}});
    let Push::JobEnded(end) = &read_mine(&child)[1] else {
        panic!("子代理的回报")
    };
    assert_eq!(
        (end.reason, end.text.as_str()),
        (JobReason::Undone, "查到一半")
    );
    // 核心 7-12 下：跑到最长时间、输出太大停掉的。
    for (reason, want) in [
        ("timed_out", JobReason::TimedOut),
        ("too_large", JobReason::TooLarge),
        // 核心 MN-1：监视的命令出得太勤被停下（排期第 37 条）。
        ("too_chatty", JobReason::TooChatty),
    ] {
        let ended = json!({"seq": 13, "kind": "job.reported", "by": {"kind": "kernel"},
            "body": {"job": "j3", "reason": reason}});
        // 先是 `Reported(13)`（落盘的序号），再是结束。
        let Push::JobEnded(end) = &read_mine(&ended)[1] else {
            panic!("{reason}")
        };
        assert_eq!(end.reason, want);
    }
    // message.user：这个界面发的（cause 认得）是序号，别的带来处和字。
    let said = |by: serde_json::Value, cause: &str| {
        json!({"seq": 12, "kind": "message.user", "by": by, "cause": cause,
            "body": {"blocks": [{"type": "text", "text": "看看测试"}]}})
    };
    let mine = |c: &str| c == "tui-1";
    let person = json!({"kind": "person"});
    assert_eq!(
        plain(crate::core::push::read(
            &said(person.clone(), "tui-1"),
            &mine
        )),
        [Push::UserMessage(12)]
    );
    // 这个界面发的那句里有只给了路径的附件（核心 AT-1）：序号后面再交这一句附的，界面照先后补「仅路径」。
    let with_path = json!({"seq": 14, "kind": "message.user", "by": person.clone(), "cause": "tui-1",
        "body": {"blocks": [{"type": "text", "text": "看看 [视频 1]"},
            {"type": "path", "name": "旅行.mp4", "path": "/home/me/旅行.mp4", "size": 31_457_280}]}});
    let got = plain(crate::core::push::read(&with_path, &mine));
    assert_eq!(got[0], Push::UserMessage(14));
    match &got[1] {
        Push::SentAttached { seq: 14, attached } => assert!(attached[0].path_only),
        other => panic!("{other:?}"),
    }
    // 带着图的也交：界面配上核心存好的那一份，撤销放回输入框再发时引用（2026-12-17）
    let with_image = json!({"seq": 15, "kind": "message.user", "by": person.clone(), "cause": "tui-1",
        "body": {"blocks": [{"type": "text", "text": "看看 [图片 1]"},
            {"type": "image", "blob": "sha256:aa", "name": "晚霞.png", "media_type": "image/png"}]}});
    match &plain(crate::core::push::read(&with_image, &mine))[1] {
        Push::SentAttached { seq: 15, attached } => {
            assert_eq!(attached[0].blob.as_deref(), Some("sha256:aa"));
        }
        other => panic!("{other:?}"),
    }
    let foreign = |by| match plain(crate::core::push::read(&said(by, "web-7"), &mine)).remove(0) {
        Push::Foreign(f) => (f.seq, f.from, f.text),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        foreign(person),
        (12, Sender::Person(None), "看看测试".into()),
        "同一个人在别处说的"
    );
    let harness = json!({"kind": "harness", "name": "claude-code"});
    assert_eq!(foreign(harness).1, Sender::Harness("claude-code".into()));
    let session = json!({"kind": "session", "id": "s-child"});
    assert_eq!(foreign(session).1, Sender::Session("s-child".into()));
    // 人建的定时任务交进来的照你说的话画（2026-10-27 项目主人），不写「收到你在其他端发送的消息」。
    let schedule = json!({"kind": "schedule", "schedule": "t3", "person": true});
    assert_eq!(
        plain(crate::core::push::read(
            &said(schedule, "schedule/t3/1"),
            &mine
        )),
        [Push::Said {
            seq: 12,
            text: "看看测试".into(),
            attached: Vec::new(),
        }]
    );
    // 循环交进来的那句不当你的话画，带上这一句（2026-11-22 项目主人）；光打 `/loop` 交的出厂英文（`by.builtin`，核心 FX-15）
    // 不带字。
    for looped in ["fixed", "dynamic"] {
        let by = json!({"kind": "schedule", "schedule": "t3", "loop": looped});
        assert_eq!(
            plain(crate::core::push::read(&said(by, "schedule/t3/1"), &mine)),
            [Push::Wake {
                seq: 12,
                text: Some("看看测试".into()),
                looping: true
            }],
            "{looped}"
        );
    }
    let builtin = json!({"kind": "schedule", "schedule": "t3", "loop": "dynamic", "person": true, "builtin": true});
    assert_eq!(
        plain(crate::core::push::read(
            &said(builtin, "schedule/t3/1"),
            &mine
        )),
        [Push::Wake {
            seq: 12,
            text: None,
            looping: true
        }]
    );
    // AI 自己挂的定时触发（核心 FX-21：没有 `loop`、没有 `person`）也不当你的话画。
    let once = json!({"kind": "schedule", "schedule": "t4"});
    assert_eq!(
        plain(crate::core::push::read(&said(once, "schedule/t4/1"), &mine)),
        [Push::Wake {
            seq: 12,
            text: Some("看看测试".into()),
            looping: false
        }]
    );
}

/// 人敲 `/loop` 当场开的第一轮带着人敲的那一行（`body.command`，核心 FX-15）：照那一行画成你发的话，不画循环的那一行
/// 旁白（2026-11-22 项目主人：「我发什么消息，显示就该是什么消息」）。
#[test]
fn the_first_round_a_typed_loop_opens_is_your_words() {
    let mine = |c: &str| c == "tui-1";
    let typed = |by: serde_json::Value, line: &str| {
        json!({"seq": 12, "kind": "message.user", "by": by, "cause": "schedule/t2/1",
            "body": {"blocks": [{"type": "text", "text": "看看 CI"}],
                "command": {"name": line.split(' ').next().unwrap_or_default().trim_start_matches('/'), "text": line}}})
    };
    let looped = json!({"kind": "schedule", "schedule": "t2", "loop": "fixed", "person": true});
    let line = "/loop 5m 看看 CI";
    assert_eq!(
        plain(crate::core::push::read(&typed(looped, line), &mine)),
        [Push::Said {
            seq: 12,
            text: line.into(),
            attached: Vec::new(),
        }]
    );
}

#[test]
fn a_job_started_as_an_agent_is_read_as_an_agent() {
    // 协议里任务的种类是 `agent`、`command`（核心 `agents.md` 的样本）：10-01 改名的是工具，不是这一格（review，2026-10-11）。
    for (what, agent) in [("agent", true), ("command", false)] {
        let result = json!({"seq": 9, "kind": "tool.result", "by": {"kind": "tool", "call_id": "c"},
            "body": {"call_id": "c", "status": "ok", "blocks": [],
                "effects": [{"kind": "job.started", "job": "j3", "what": what, "title": "t"}]}});
        let Push::JobStarted(start) = &read_mine(&result)[0] else {
            panic!("派出去的任务")
        };
        assert_eq!(start.agent, agent, "{what}");
    }
}

#[test]
fn a_peer_going_idle_is_read_with_its_reason_and_last_line() {
    // 核心 C-6「空了告诉我」：`peer.idle`，`status` 可以没有。
    let idle = json!({"seq": 30, "kind": "peer.idle", "by": {"kind": "session", "id": "w"},
        "cause": "w/idle/m/1", "body": {"session": "0192f3a0-1111-7abc-8def-001122334455",
        "reason": "idle", "status": "算完了，结果是 55"}});
    assert_eq!(
        read_mine(&idle),
        vec![Push::PeerIdle {
            session: "0192f3a0-1111-7abc-8def-001122334455".into(),
            reason: "idle".into(),
            status: Some("算完了，结果是 55".into()),
        }]
    );
    let gone = json!({"seq": 31, "kind": "peer.idle", "by": {"kind": "kernel"},
        "body": {"session": "s", "reason": "gone"}});
    assert_eq!(
        read_mine(&gone),
        vec![Push::PeerIdle {
            session: "s".into(),
            reason: "gone".into(),
            status: None
        }]
    );
}

#[test]
fn a_foreground_subagent_is_marked() {
    // 核心 T-1 下：预设关了「后台运行」时子代理在前台跑，`job.started` 带 `foreground: true`，不当后台任务画。
    let result = json!({"seq": 9, "kind": "tool.result", "by": {"kind": "tool", "call_id": "call_1"},
        "body": {"call_id": "call_1", "status": "ok", "blocks": [{"type": "text", "text": "好了"}],
            "effects": [{"kind": "job.started", "job": "j3", "what": "agent", "title": "查文档",
                "session": "s-child", "foreground": true}]}});
    let Push::JobStarted(start) = &read_mine(&result)[0] else {
        panic!("派了一个任务");
    };
    assert!(start.foreground);
    let listed =
        crate::core::push::JobStart::listed(&json!({"job": "j3", "what": "agent", "title": "x"}));
    assert!(!listed.foreground, "不写的是后台的");
}

#[test]
fn a_forked_subagent_is_marked_in_both_shapes() {
    // 核心 A-F 补：fork 出来的子代理 `job.started` 和订阅回应的 `jobs` 都带 `fork: true`；别的不写。
    let result = json!({"seq": 9, "kind": "tool.result", "by": {"kind": "tool", "call_id": "call_1"},
        "body": {"call_id": "call_1", "status": "ok", "blocks": [{"type": "text", "text": "好了"}],
            "effects": [{"kind": "job.started", "job": "j4", "what": "agent", "title": "分头查",
                "session": "s-fork", "fork": true}]}});
    let Push::JobStarted(start) = &read_mine(&result)[0] else {
        panic!("派了一个任务");
    };
    assert!(start.fork);
    let listed = crate::core::push::JobStart::listed(
        &json!({"job": "j4", "what": "agent", "title": "x", "fork": true}),
    );
    assert!(listed.fork);
    let plain = crate::core::push::JobStart::listed(&json!({"job": "j3", "what": "agent"}));
    assert!(!plain.fork, "不写的不是 fork");
}

#[test]
fn a_batch_of_lines_from_a_watched_command_is_read() {
    // 核心 MN-1（排期第 37 条）：`job.lines` 不带 turn，不是了结。
    use crate::core::push::JobLines;
    let event = json!({"seq": 20, "kind": "job.lines", "by": {"kind": "kernel"},
        "body": {"job": "j4", "text": "a\nb\n", "lines": 2, "omitted": 0}});
    assert_eq!(
        read_mine(&event),
        [Push::JobLines(JobLines {
            job: "j4".into(),
            text: "a\nb\n".into(),
            lines: 2,
        })]
    );
}

#[test]
fn which_head_you_said_it_on_is_read() {
    // 核心 VN-1：人在本机的头上说的带 `head`（握手报的种类）。
    use crate::core::push::Sender;
    let said = json!({"seq": 20, "kind": "message.user", "by": {"kind": "person", "head": "web"},
        "cause": "web-1", "body": {"blocks": [{"type": "text", "text": "在网页说的"}]}});
    let Push::Foreign(said) = plain(crate::core::push::read(&said, &|_| false)).remove(0) else {
        panic!("别处来的话")
    };
    assert_eq!(said.from, Sender::Person(Some("web".into())));
}

#[test]
fn venue_speakers_and_pokes_are_read() {
    // 核心 VW-2、VP-1补：场所里的人带平台身份、那条消息写的名字、是不是管理员；戳了一下的带后缀。
    use crate::core::push::{Sender, Speaker};
    let said = |by: serde_json::Value, venue: serde_json::Value| {
        let event = json!({"seq": 21, "kind": "message.user", "by": by, "cause": "fq-1",
            "body": {"blocks": [], "venue": venue}});
        match plain(crate::core::push::read(&event, &|_| false)).remove(0) {
            Push::Foreign(said) => said,
            other => panic!("{other:?}"),
        }
    };
    let group = |id: &str, role: &str| json!({"kind": "external", "venue": "qq:group:1", "id": id, "role": role});
    let poked = said(
        group("qq:20002", "manager"),
        json!({"msg": "1", "name": "小美", "poke": true, "poke_text": "的小脑袋"}),
    );
    assert_eq!(
        poked.from,
        Sender::External(Speaker {
            id: Some("qq:20002".into()),
            name: Some("小美".into()),
            manager: true,
        })
    );
    assert_eq!(poked.poke.as_deref(), Some("的小脑袋"));
    let bare = said(
        group("qq:20001", "member"),
        json!({"msg": "2", "poke": true}),
    );
    assert_eq!(bare.poke.as_deref(), Some(""), "没设后缀的也是戳");
    assert!(matches!(
        bare.from,
        Sender::External(Speaker {
            manager: false,
            name: None,
            ..
        })
    ));
    let plain = said(
        group("qq:20001", "member"),
        json!({"msg": "3", "name": "阿杰"}),
    );
    assert_eq!(plain.poke, None);
    // 对应表认出的主人（`person` 带 `via`）在场所里也照昵称、号写。
    let owner = said(
        json!({"kind": "person", "via": "qq:10001"}),
        json!({"msg": "4", "name": "主人"}),
    );
    assert_eq!(
        owner.from,
        Sender::External(Speaker {
            id: Some("qq:10001".into()),
            name: Some("主人".into()),
            manager: false,
        })
    );
}

/// 模块发的话照别处来的画；旧日志里长期目标自己开一轮的那一句（模块 `goal`、没有人敲的那一行）收成一行，英文续轮提示
/// 不露（核心 GOAL-RM，2026-12-04 core1）；人敲 `/goal <目标>` 当场开的第一轮照人敲的那一行画成你的话（核心 FX-15）。
#[test]
fn a_module_says_from_elsewhere_and_an_old_goal_round_is_one_line() {
    let event = |id: &str, body: serde_json::Value| {
        json!({"seq": 31, "kind": "message.user", "by": {"kind": "module", "id": id},
            "cause": "goal-3-019a7c2e-5b1f-7d3a-9c41-2e6f8a1b3c4d", "body": body})
    };
    let words = |t: &str| json!({"blocks": [{"type": "text", "text": t}]});
    let memory = read_mine(&event("memory", words("想起来了")));
    assert!(matches!(memory[..], [Push::Foreign(_)]), "{memory:?}");
    let round = read_mine(&event("goal", words("<goal_round>接着做</goal_round>")));
    assert_eq!(round, [Push::Continued { seq: 31 }]);
    let typed = json!({"blocks": [{"type": "text", "text": "把测试修绿"}],
        "command": {"name": "goal", "text": "/goal 把测试修绿"}});
    assert_eq!(
        plain(read_mine(&event("goal", typed))),
        [Push::Said {
            seq: 31,
            text: "/goal 把测试修绿".into(),
            attached: Vec::new(),
        }]
    );
}
