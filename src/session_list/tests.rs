use super::{SessionList, short};
use crate::core::SessionInfo;

fn info(session: &str, title: Option<&str>, pinned: bool, active: Option<&str>) -> SessionInfo {
    SessionInfo {
        session: session.into(),
        title: title.map(str::to_string),
        named: false,
        pinned,
        cwd: None,
        busy: false,
        last_active: active.map(|a| a.parse().unwrap()),
        preview: None,
        persona: None,
        preset: None,
        tokens: 0,
        context: None,
        terminal: false,
        waiting: false,
        viewed: false,
        archived: false,
        last_spoken: None,
        listed_by: None,
        operable: false,
    }
}

fn order(list: &SessionList) -> Vec<&str> {
    list.matches().iter().map(|s| s.session.as_str()).collect()
}

#[test]
fn pinned_come_first_then_the_latest_spoken_then_the_core_order() {
    let mut list = SessionList::default();
    list.replace(vec![
        info("0000-aaaaaaaa", Some("新的"), false, None),
        info("0000-bbbbbbbb", Some("旧的"), false, None),
        info("0000-cccccccc", Some("置顶"), true, None),
    ]);
    assert_eq!(
        order(&list),
        ["0000-cccccccc", "0000-aaaaaaaa", "0000-bbbbbbbb"]
    );
    let spoke = |session: &str, at: &str| SessionInfo {
        last_spoken: Some(at.parse().unwrap()),
        ..info(session, None, false, Some(at))
    };
    list.replace(vec![
        spoke("0000-aaaaaaaa", "2026-10-01T08:00:00Z"),
        spoke("0000-bbbbbbbb", "2026-10-01T09:00:00Z"),
    ]);
    assert_eq!(
        order(&list),
        ["0000-bbbbbbbb", "0000-aaaaaaaa"],
        "照人最后一次发话（2026-11-16 项目主人）"
    );
    // 正在用的永远最上面，置顶的、人发过话的都排在它后面（2026-10-18 项目主人）。
    list.current = Some("0000-aaaaaaaa".into());
    list.replace(vec![
        spoke("0000-aaaaaaaa", "2026-10-01T08:00:00Z"),
        spoke("0000-bbbbbbbb", "2026-10-01T09:00:00Z"),
        info("0000-cccccccc", None, true, None),
    ]);
    assert_eq!(
        order(&list),
        ["0000-aaaaaaaa", "0000-cccccccc", "0000-bbbbbbbb"]
    );
}

#[test]
fn the_rest_follow_when_a_person_last_spoke_not_the_latest_activity() {
    // 2026-11-16 项目主人：循环、定时任务这些没人说话的轮不挪；没人说过话的照开的时刻（编号是 UUIDv7）。
    let spoke = |session: &str, spoken: &str, active: &str| SessionInfo {
        last_spoken: Some(spoken.parse().unwrap()),
        ..info(session, None, false, Some(active))
    };
    let mut list = SessionList::default();
    list.replace(vec![
        spoke(
            "0000-aaaaaaaa",
            "2026-11-16T01:00:00Z",
            "2026-11-16T09:00:00Z",
        ),
        spoke(
            "0000-bbbbbbbb",
            "2026-11-16T03:00:00Z",
            "2026-11-16T03:00:00Z",
        ),
        info(
            "019a8b2c-3d4e-7f00-8000-cccccccccccc",
            None,
            false,
            Some("2026-11-16T10:00:00Z"),
        ),
        spoke(
            "0000-dddddddd",
            "2026-11-16T02:00:00Z",
            "2026-11-16T02:00:00Z",
        ),
    ]);
    assert_eq!(
        order(&list),
        [
            "0000-bbbbbbbb",
            "0000-dddddddd",
            "0000-aaaaaaaa",
            "019a8b2c-3d4e-7f00-8000-cccccccccccc"
        ],
        "开在 2025 年、没人说过话的排在最后"
    );
}

#[test]
fn archives_come_after_every_other_session_even_pinned_but_not_the_current_one() {
    // 排期第 38 条（核心设计 58 第三节第 4 条）：存档单独一段，排在别的会话后面。
    let archive = |session: &str, pinned: bool, active: &str| SessionInfo {
        archived: true,
        ..info(session, None, pinned, Some(active))
    };
    let mut list = SessionList::default();
    list.replace(vec![
        archive("0000-aaaaaaaa", true, "2026-10-01T10:00:00Z"),
        info("0000-bbbbbbbb", None, false, Some("2026-10-01T08:00:00Z")),
        archive("0000-cccccccc", false, "2026-10-01T11:00:00Z"),
        info("0000-dddddddd", None, true, None),
    ]);
    assert_eq!(
        order(&list),
        [
            "0000-dddddddd",
            "0000-bbbbbbbb",
            "0000-aaaaaaaa",
            "0000-cccccccc"
        ]
    );
    list.current = Some("0000-cccccccc".into());
    list.replace(list.all.clone());
    assert_eq!(order(&list)[0], "0000-cccccccc", "正在看的存档照旧最上面");
}

#[test]
fn ticked_ones_are_deleted_together_and_the_pick_stays_where_it_was() {
    // 2026-10-01 项目主人：删完光标跳回第一个、不能批量删。
    let mut list = SessionList::default();
    list.replace(vec![
        info("0000-aaaaaaaa", Some("一"), false, None),
        info("0000-bbbbbbbb", Some("二"), false, None),
        info("0000-cccccccc", Some("三"), false, None),
        info("0000-dddddddd", Some("四"), false, None),
    ]);
    list.step(true);
    assert_eq!(list.doomed(), ["0000-bbbbbbbb"], "没勾的删选中的");
    list.tick();
    list.step(true);
    list.tick();
    assert_eq!(
        list.doomed(),
        ["0000-bbbbbbbb", "0000-cccccccc"],
        "勾了的全删"
    );
    list.tick();
    assert_eq!(list.doomed(), ["0000-bbbbbbbb"], "再按取消");
    list.step(false);
    list.step(false);
    list.tick();
    assert_eq!(
        list.doomed(),
        ["0000-aaaaaaaa", "0000-bbbbbbbb"],
        "正在用的也能勾（2026-11-02 项目主人）"
    );
    list.tick();
    list.step(true);
    list.remove(&["0000-bbbbbbbb".to_string()]);
    assert_eq!(
        list.picked().unwrap().session,
        "0000-cccccccc",
        "停在原来的位置，下面那个补上来"
    );
    assert!(list.ticked.is_empty());
    list.step(true);
    list.step(true);
    list.remove(&["0000-dddddddd".to_string()]);
    assert_eq!(
        list.picked().unwrap().session,
        "0000-cccccccc",
        "删的是最后一个：停在新的最后一个"
    );
}

#[test]
fn ctrl_a_ticks_every_match_and_again_clears() {
    // 2026-10-01 项目主人：做 Ctrl+A 全选（有 222 个未命名会话要删）。
    let mut list = SessionList::default();
    list.replace(vec![
        info("0000-aaaaaaaa", Some("一"), false, None),
        info("0000-bbbbbbbb", None, false, None),
        info("0000-cccccccc", None, false, None),
    ]);
    list.typed("cccc".into());
    list.tick_all();
    assert_eq!(list.ticked, ["0000-cccccccc"], "只勾对得上的");
    list.typed(String::new());
    list.tick_all();
    assert_eq!(
        list.doomed(),
        ["0000-aaaaaaaa", "0000-bbbbbbbb", "0000-cccccccc"],
        "连正在用的一起勾（2026-11-02 项目主人）"
    );
    list.tick_all();
    assert!(list.ticked.is_empty(), "全都勾着：全部取消");
}

#[test]
fn typing_filters_titles_and_short_ids_and_the_pick_follows_its_session() {
    let mut list = SessionList::default();
    list.replace(vec![
        info("0000-aaaaaaaa", Some("回文函数"), false, None),
        info("0000-bbbbbbbb", Some("Rust 宏"), false, None),
    ]);
    list.typed("rust".into());
    assert_eq!(order(&list), ["0000-bbbbbbbb"], "不分大小写");
    list.typed("aaaa".into());
    assert_eq!(order(&list), ["0000-aaaaaaaa"], "短编号也算");
    list.typed(String::new());
    list.step(true);
    assert_eq!(list.picked().unwrap().session, "0000-bbbbbbbb");
    // 重读以后（置顶了、删了一个）选中的还是它。
    list.replace(vec![
        info("0000-bbbbbbbb", Some("Rust 宏"), true, None),
        info("0000-aaaaaaaa", Some("回文函数"), false, None),
    ]);
    assert_eq!(list.picked().unwrap().session, "0000-bbbbbbbb");
    assert_eq!(short("0192f3a0-1111-7abc-8def-001122334455"), "22334455");
}

#[test]
fn deleting_the_current_one_moves_to_the_latest_of_the_rest() {
    // 2026-11-02 项目主人：删当前会话切到最近的那个；全删光了进空会话（`None`，开新会话）。
    let mut list = SessionList::default();
    list.replace(vec![
        info("0000-aaaaaaaa", None, false, Some("2026-11-02T08:00:00Z")),
        info("0000-bbbbbbbb", None, false, Some("2026-11-02T09:00:00Z")),
        info("0000-cccccccc", None, true, Some("2026-11-02T07:00:00Z")),
    ]);
    let gone = |ids: &[&str]| ids.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(
        list.next_after(&gone(&["0000-aaaaaaaa"])).as_deref(),
        Some("0000-bbbbbbbb"),
        "最近有动静的，不管置顶"
    );
    assert_eq!(
        list.next_after(&gone(&["0000-aaaaaaaa", "0000-bbbbbbbb", "0000-cccccccc"])),
        None
    );
}

/// 核心 VL-1：列进来的场所会话只能看（核心拒删除）：删了正在用的不切到它，勾不上它，`Ctrl+D` 不带它。
#[test]
fn listed_venue_sessions_are_neither_picked_nor_ticked_nor_deleted() {
    let mut list = SessionList::default();
    let voice = SessionInfo {
        listed_by: Some("voice-assistant".into()),
        ..info(
            "voice:private:owner",
            None,
            false,
            Some("2026-12-11T09:00:00Z"),
        )
    };
    list.replace(vec![
        voice,
        info("0000-aaaaaaaa", None, false, Some("2026-12-10T09:00:00Z")),
        info("0000-bbbbbbbb", None, false, Some("2026-12-09T09:00:00Z")),
    ]);
    let gone = ["0000-aaaaaaaa".to_string()];
    assert_eq!(list.next_after(&gone).as_deref(), Some("0000-bbbbbbbb"));
    assert_eq!(list.picked().unwrap().session, "voice:private:owner");
    list.tick();
    assert!(list.ticked.is_empty(), "勾不上");
    assert!(list.doomed().is_empty(), "选中它按 Ctrl+D 不删");
    list.tick_all();
    assert_eq!(list.ticked, ["0000-aaaaaaaa", "0000-bbbbbbbb"]);
    assert_eq!(list.doomed(), ["0000-aaaaaaaa", "0000-bbbbbbbb"]);
}

/// 核心 VL-1 补：能操作的那个（`operable`）照本机会话勾、删；删了正在用的照旧不切到它。
#[test]
fn an_operable_venue_session_can_be_ticked_and_deleted_but_is_not_picked() {
    let mut list = SessionList::default();
    let voice = SessionInfo {
        listed_by: Some("voice-assistant".into()),
        operable: true,
        ..info(
            "voice:private:owner",
            None,
            false,
            Some("2026-12-11T09:00:00Z"),
        )
    };
    list.replace(vec![
        voice,
        info("0000-aaaaaaaa", None, false, Some("2026-12-10T09:00:00Z")),
    ]);
    assert_eq!(list.doomed(), ["voice:private:owner"]);
    list.tick();
    assert_eq!(list.ticked, ["voice:private:owner"]);
    assert_eq!(list.next_after(&[]).as_deref(), Some("0000-aaaaaaaa"));
}

#[test]
fn only_matches_id_prefix_or_unique_fuzzy_title() {
    let mut list = SessionList::default();
    list.replace(vec![
        info(
            "0192f3a0-1111-7abc-8def-111122223333",
            Some("Rust 宏"),
            false,
            None,
        ),
        info(
            "0192f3a0-2222-7abc-8def-444455556666",
            Some("Rust 异步"),
            false,
            None,
        ),
        info(
            "0192f3a0-3333-7abc-8def-777788889999",
            Some("回文函数"),
            false,
            None,
        ),
    ]);
    assert_eq!(
        list.only("22223333").map(|s| s.session.as_str()),
        Some("0192f3a0-1111-7abc-8def-111122223333")
    );
    assert_eq!(
        list.only("5555").map(|s| s.session.as_str()),
        Some("0192f3a0-2222-7abc-8def-444455556666")
    );
    assert_eq!(
        list.only("回文").map(|s| s.session.as_str()),
        Some("0192f3a0-3333-7abc-8def-777788889999")
    );
    assert_eq!(list.only("Rust"), None, "命中多个时返回 None 打开列表");
    assert_eq!(list.only("不存在"), None);
}
