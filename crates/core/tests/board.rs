use git_viewme_core::{
    Board, Card, CardMove, Column, CoreError, IssueLink, IssueState, board_from_pages,
    card_move_request,
};
use serde_json::{Value, json};

const PROJECT_URL: &str = "https://github.com/users/sadermine/projects/7";

/// The first page of the board query against GitHub's public roadmap project, trimmed to three
/// items: one `Paused`, one `Up Next` and one with no status. The two `optionId` values were
/// added after the recording, from a later read of the same project.
const RECORDED: &str = include_str!("fixtures/public-roadmap-board.json");

/// The board query against sadermine/git-viewme's project 15, trimmed to the items of #11, #24,
/// #28, #79 and #80. #80 is blocked by #79, which is open and in progress; #28 by #24 and #11, both
/// closed and in Done; #24 by #11. No card on the project had a parent, so #28's `parent` was added
/// after the recording, from a read of github/gh-aw-mcpg#17731, a public issue that has one.
const RECORDED_LINKS: &str = include_str!("fixtures/project-links-board.json");

fn page(field: Value, items: Value) -> String {
    json!({ "data": { "repositoryOwner": { "projectV2": {
        "id": "PVT_project",
        "url": PROJECT_URL,
        "field": field,
        "items": { "pageInfo": { "hasNextPage": false, "endCursor": null }, "nodes": items }
    }}}})
    .to_string()
}

fn status_field(names: &[&str]) -> Value {
    let options: Vec<Value> = names
        .iter()
        .map(|name| json!({ "id": format!("id-{name}"), "name": name }))
        .collect();
    json!({ "id": "PVTSSF_status", "options": options })
}

fn issue(status: Option<&str>, number: u32) -> Value {
    json!({
        "id": format!("PVTI_{number}"),
        "isArchived": false,
        "fullDatabaseId": format!("{number}00"),
        "fieldValueByName": status
            .map(|name| json!({ "name": name, "optionId": format!("id-{name}") })),
        "content": {
            "id": format!("I_{number}"),
            "title": format!("Issue {number}"),
            "number": number,
            "url": format!("https://github.com/sadermine/repo/issues/{number}"),
            "labels": { "nodes": [{ "name": "bug" }] },
            "state": "OPEN",
            "parent": null,
            "blockedBy": { "nodes": [] },
            "subIssues": { "nodes": [] }
        }
    })
}

/// A link as the board query sends it, to issue `I_<number>` of `repository`.
fn link(number: u32, state: &str, repository: &str) -> Value {
    json!({
        "id": format!("I_{number}"),
        "number": number,
        "title": format!("Issue {number}"),
        "state": state,
        "repository": { "nameWithOwner": repository }
    })
}

/// Each card's blockers as (card, blocker number, the blocker's card).
fn blockers(board: &Board) -> Vec<(&str, u32, Option<&str>)> {
    board
        .columns
        .iter()
        .flat_map(|column| &column.cards)
        .flat_map(|card| {
            card.blocked_by
                .iter()
                .map(|link| (card.item_id.as_str(), link.number, link.item_id.as_deref()))
        })
        .collect()
}

/// Each column as its name, its option ID and the IDs of its cards, in board order.
fn columns(board: &Board) -> Vec<(&str, Option<&str>, Vec<&str>)> {
    board
        .columns
        .iter()
        .map(|column| {
            (
                column.name.as_str(),
                column.option_id.as_deref(),
                column
                    .cards
                    .iter()
                    .map(|card| card.item_id.as_str())
                    .collect(),
            )
        })
        .collect()
}

fn counts(board: &Board) -> Vec<(&str, usize)> {
    board
        .columns
        .iter()
        .map(|column| (column.name.as_str(), column.cards.len()))
        .collect()
}

#[test]
fn board_from_pages_items_across_pages_follow_status_option_order() {
    let options = status_field(&["Backlog", "Ready", "Done"]);
    let first = page(
        options.clone(),
        json!([issue(Some("Done"), 1), issue(Some("Backlog"), 2)]),
    );
    let second = page(options, json!([issue(Some("Done"), 3)]));

    let board = board_from_pages([first.as_str(), second.as_str()]).unwrap();

    assert_eq!(counts(&board), [("Backlog", 1), ("Ready", 0), ("Done", 2)]);
    assert_eq!(
        board.columns[0].cards[0],
        Card {
            item_id: "PVTI_2".into(),
            title: "Issue 2".into(),
            number: Some(2),
            url: "https://github.com/sadermine/repo/issues/2".into(),
            labels: vec!["bug".into()],
            parent: None,
            blocked_by: vec![],
            children: vec![],
        }
    );
}

#[test]
fn board_from_pages_items_without_a_known_status_go_first_in_no_status() {
    let body = page(
        status_field(&["Backlog", "Done"]),
        json!([
            issue(Some("Done"), 1),
            issue(None, 2),
            issue(Some("Deleted option"), 3)
        ]),
    );

    let board = board_from_pages([body.as_str()]).unwrap();

    assert_eq!(
        counts(&board),
        [("No status", 2), ("Backlog", 0), ("Done", 1)]
    );
}

#[test]
fn board_from_pages_project_without_status_field_puts_every_item_in_no_status() {
    let body = page(Value::Null, json!([issue(None, 1), issue(None, 2)]));

    let board = board_from_pages([body.as_str()]).unwrap();

    assert_eq!(counts(&board), [("No status", 2)]);
}

#[test]
fn board_from_pages_status_field_that_is_not_single_select_counts_as_no_status_field() {
    let body = page(json!({}), json!([issue(None, 1)]));

    let board = board_from_pages([body.as_str()]).unwrap();

    assert_eq!(counts(&board), [("No status", 1)]);
}

#[test]
fn board_from_pages_archived_items_are_left_out() {
    let mut archived = issue(Some("Backlog"), 2);
    archived["isArchived"] = json!(true);
    let body = page(
        status_field(&["Backlog"]),
        json!([issue(Some("Backlog"), 1), archived]),
    );

    let board = board_from_pages([body.as_str()]).unwrap();

    assert_eq!(counts(&board), [("Backlog", 1)]);
}

#[test]
fn board_from_pages_draft_has_title_only_and_opens_in_the_project() {
    let draft = json!({
        "id": "PVTI_draft",
        "isArchived": false,
        "fullDatabaseId": "555",
        "fieldValueByName": { "name": "Backlog", "optionId": "id-Backlog" },
        "content": { "title": "Draft idea" }
    });
    let body = page(status_field(&["Backlog"]), json!([draft]));

    let board = board_from_pages([body.as_str()]).unwrap();

    assert_eq!(
        board.columns[0],
        Column {
            name: "Backlog".into(),
            option_id: Some("id-Backlog".into()),
            cards: vec![Card {
                item_id: "PVTI_draft".into(),
                title: "Draft idea".into(),
                number: None,
                url: format!("{PROJECT_URL}?pane=issue&itemId=555"),
                labels: vec![],
                parent: None,
                blocked_by: vec![],
                children: vec![],
            }],
        }
    );
}

#[test]
fn board_from_pages_missing_project_is_not_found() {
    let body = json!({ "data": { "repositoryOwner": { "projectV2": null } } }).to_string();

    assert_eq!(board_from_pages([body.as_str()]), Err(CoreError::NotFound));
}

#[test]
fn board_from_pages_project_without_status_field_has_no_field_to_move_with() {
    let body = page(Value::Null, json!([issue(None, 1)]));

    let board = board_from_pages([body.as_str()]).unwrap();

    assert_eq!(board.project_id, "PVT_project");
    assert_eq!(board.status_field_id, None);
}

#[test]
fn board_from_pages_empty_project_without_status_field_has_no_columns() {
    let body = page(Value::Null, json!([]));

    let board = board_from_pages([body.as_str()]).unwrap();

    assert!(board.columns.is_empty());
    assert_eq!(board.status_field_id, None);
}

#[test]
fn board_from_pages_recorded_board_carries_the_ids_a_move_names() {
    let board = board_from_pages([RECORDED]).unwrap();

    assert_eq!(board.project_id, "PVT_kwDNJr_NE10");
    assert_eq!(
        board.status_field_id.as_deref(),
        Some("PVTSSF_lADNJr_NE13Nml4")
    );
    assert_eq!(
        columns(&board),
        [
            ("No status", None, vec!["PVTI_lADNJr_NE13OA0SSnA"]),
            ("Up Next", Some("f75ad846"), vec!["PVTI_lADNJr_NE13OAALQrQ"]),
            ("Exploring", Some("bebfd2a1"), vec![]),
            ("Shipped", Some("7bdf8bc2"), vec![]),
            ("Paused", Some("0b6e37be"), vec!["PVTI_lADNJr_NE13OBakjpw"]),
        ]
    );
}

/// The move a drop of `card` on column `to` sends, built from the board as the interface does.
fn move_on(board: &Board, card: &Card, to: usize) -> CardMove {
    CardMove {
        project_id: board.project_id.clone(),
        item_id: card.item_id.clone(),
        field_id: board.status_field_id.clone().unwrap(),
        option_id: board.columns[to].option_id.clone().unwrap(),
    }
}

#[test]
fn card_move_request_to_a_lane_sets_status_to_its_option() {
    let board = board_from_pages([RECORDED]).unwrap();
    let paused = &board.columns[4].cards[0];

    let variables = card_move_request(&move_on(&board, paused, 1));

    assert_eq!(
        variables,
        json!({
            "project": "PVT_kwDNJr_NE10",
            "item": "PVTI_lADNJr_NE13OBakjpw",
            "field": "PVTSSF_lADNJr_NE13Nml4",
            "option": "f75ad846",
        })
    );
}

#[test]
fn board_from_pages_every_item_with_a_status_shows_no_no_status_column() {
    let body = page(
        status_field(&["Backlog", "Done"]),
        json!([issue(Some("Done"), 1), issue(Some("Backlog"), 2)]),
    );

    let board = board_from_pages([body.as_str()]).unwrap();

    assert_eq!(counts(&board), [("Backlog", 1), ("Done", 1)]);
}

#[test]
fn card_move_deserializes_from_the_interface_shape() {
    let card_move: CardMove = serde_json::from_value(json!({
        "project_id": "PVT_1",
        "item_id": "PVTI_1",
        "field_id": "PVTSSF_1",
        "option_id": "f75ad846",
    }))
    .unwrap();

    assert_eq!(card_move.option_id, "f75ad846");
}

#[test]
fn card_move_without_an_option_is_refused_so_no_card_moves_to_no_status() {
    let card_move = serde_json::from_value::<CardMove>(json!({
        "project_id": "PVT_1",
        "item_id": "PVTI_1",
        "field_id": "PVTSSF_1",
        "option_id": null,
    }));

    assert!(card_move.is_err());
}

#[test]
fn board_from_pages_options_with_the_same_name_each_keep_their_own_cards() {
    let field = json!({ "id": "PVTSSF_status", "options": [
        { "id": "opt-a", "name": "Done" },
        { "id": "opt-b", "name": "Done" },
    ]});
    let mut first = issue(None, 1);
    first["fieldValueByName"] = json!({ "name": "Done", "optionId": "opt-a" });
    let mut second = issue(None, 2);
    second["fieldValueByName"] = json!({ "name": "Done", "optionId": "opt-b" });
    let body = page(field, json!([first, second]));

    let board = board_from_pages([body.as_str()]).unwrap();

    assert_eq!(
        columns(&board),
        [
            ("Done", Some("opt-a"), vec!["PVTI_1"]),
            ("Done", Some("opt-b"), vec!["PVTI_2"]),
        ]
    );
}

#[test]
fn board_from_pages_option_named_no_status_and_the_no_status_lane_are_two_columns() {
    let body = page(
        status_field(&["Backlog", "No status"]),
        json!([issue(None, 1), issue(Some("No status"), 2)]),
    );

    let board = board_from_pages([body.as_str()]).unwrap();

    assert_eq!(
        columns(&board),
        [
            ("Status not set", None, vec!["PVTI_1"]),
            ("Backlog", Some("id-Backlog"), vec![]),
            ("No status", Some("id-No status"), vec!["PVTI_2"]),
        ]
    );
}

#[test]
fn board_from_pages_option_named_no_status_in_another_case_or_spacing_still_renames_the_app_lane() {
    let body = page(status_field(&[" no STATUS "]), json!([issue(None, 1)]));

    let board = board_from_pages([body.as_str()]).unwrap();

    assert_eq!(board.columns[0].name, "Status not set");
}

fn card_of(board: &Board, number: u32) -> &Card {
    board
        .columns
        .iter()
        .flat_map(|column| &column.cards)
        .find(|card| card.number == Some(number))
        .unwrap()
}

#[test]
fn board_from_pages_recorded_board_carries_each_cards_parent_and_blockers() {
    let board = board_from_pages([RECORDED_LINKS]).unwrap();
    let in_progress = "PVTI_lAHOAI8Kb84BqtBuzhNh1XM";
    let manual_refresh = "PVTI_lAHOAI8Kb84BqtBuzhG9Lh0";
    let refetch = "PVTI_lAHOAI8Kb84BqtBuzhG9LWY";
    let blocker = |number: u32, title: &str, state, item_id: &str| IssueLink {
        number,
        title: title.into(),
        state,
        repository: "sadermine/git-viewme".into(),
        item_id: Some(item_id.into()),
    };

    assert_eq!(
        card_of(&board, 80).blocked_by,
        [blocker(
            79,
            "Add a Readiness view of the project board",
            IssueState::Open,
            in_progress
        )]
    );
    assert_eq!(
        card_of(&board, 28).blocked_by,
        [
            blocker(24, "Manual refresh", IssueState::Closed, manual_refresh),
            blocker(
                11,
                "Issues view refetches every page on each open and toggle",
                IssueState::Closed,
                refetch
            ),
        ]
    );
    assert_eq!(
        card_of(&board, 28).parent,
        Some(IssueLink {
            number: 17730,
            title: "Smoke Copilot - Issue Group".into(),
            state: IssueState::Open,
            repository: "github/gh-aw-mcpg".into(),
            item_id: None,
        })
    );
    assert_eq!(card_of(&board, 79).parent, None);
    assert!(card_of(&board, 79).blocked_by.is_empty());
    let done = board
        .columns
        .iter()
        .find(|column| column.name == "Done")
        .unwrap();
    assert!(done.cards.iter().any(|card| card.item_id == manual_refresh));
}

#[test]
fn board_from_pages_blocker_on_a_later_page_still_gets_its_card() {
    let options = status_field(&["Backlog", "Done"]);
    let mut waiting = issue(Some("Backlog"), 1);
    waiting["content"]["blockedBy"]["nodes"] = json!([link(2, "OPEN", "sadermine/repo")]);
    let first = page(options.clone(), json!([waiting]));
    let second = page(options, json!([issue(Some("Done"), 2)]));

    let board = board_from_pages([first.as_str(), second.as_str()]).unwrap();

    assert_eq!(blockers(&board), [("PVTI_1", 2, Some("PVTI_2"))]);
}

#[test]
fn board_from_pages_blocker_with_the_same_number_in_another_repository_gets_no_card() {
    let mut waiting = issue(Some("Backlog"), 1);
    let mut other = link(2, "OPEN", "sadermine/other");
    other["id"] = json!("I_other_2");
    waiting["content"]["blockedBy"]["nodes"] = json!([other]);
    let body = page(
        status_field(&["Backlog"]),
        json!([waiting, issue(Some("Backlog"), 2)]),
    );

    let board = board_from_pages([body.as_str()]).unwrap();

    assert_eq!(blockers(&board), [("PVTI_1", 2, None)]);
}

#[test]
fn board_from_pages_archived_blocker_and_unreadable_blocker_get_no_card() {
    let mut waiting = issue(Some("Backlog"), 1);
    waiting["content"]["blockedBy"]["nodes"] = json!([link(2, "OPEN", "sadermine/repo"), null]);
    let mut archived = issue(Some("Backlog"), 2);
    archived["isArchived"] = json!(true);
    let body = page(status_field(&["Backlog"]), json!([waiting, archived]));

    let board = board_from_pages([body.as_str()]).unwrap();

    assert_eq!(blockers(&board), [("PVTI_1", 2, None)]);
}

#[test]
fn board_from_pages_children_carry_number_state_and_their_card() {
    let mut parent = issue(Some("Ready"), 1);
    parent["content"]["subIssues"]["nodes"] = json!([
        link(2, "OPEN", "sadermine/repo"),
        link(3, "CLOSED", "sadermine/repo"),
        link(4, "OPEN", "sadermine/repo"),
    ]);
    let body = page(
        status_field(&["Backlog", "Ready"]),
        json!([parent, issue(Some("Backlog"), 2), issue(Some("Backlog"), 3)]),
    );

    let board = board_from_pages([body.as_str()]).unwrap();

    let child = |number: u32, state, item_id: Option<&str>| IssueLink {
        number,
        title: format!("Issue {number}"),
        state,
        repository: "sadermine/repo".into(),
        item_id: item_id.map(Into::into),
    };
    assert_eq!(
        card_of(&board, 1).children,
        [
            child(2, IssueState::Open, Some("PVTI_2")),
            child(3, IssueState::Closed, Some("PVTI_3")),
            child(4, IssueState::Open, None),
        ]
    );
    assert!(card_of(&board, 1).blocked_by.is_empty());
}

#[test]
fn board_from_pages_child_on_a_later_page_still_gets_its_card() {
    let options = status_field(&["Ready", "Done"]);
    let mut parent = issue(Some("Ready"), 1);
    parent["content"]["subIssues"]["nodes"] = json!([link(2, "OPEN", "sadermine/repo")]);
    let first = page(options.clone(), json!([parent]));
    let second = page(options, json!([issue(Some("Done"), 2)]));

    let board = board_from_pages([first.as_str(), second.as_str()]).unwrap();

    let children = &card_of(&board, 1).children;
    assert_eq!(children.len(), 1);
    assert_eq!(children[0].item_id.as_deref(), Some("PVTI_2"));
}

#[test]
fn board_from_pages_child_with_the_same_number_in_another_repository_gets_no_card() {
    let mut parent = issue(Some("Ready"), 1);
    let mut other = link(2, "OPEN", "sadermine/other");
    other["id"] = json!("I_other_2");
    parent["content"]["subIssues"]["nodes"] = json!([other]);
    let body = page(
        status_field(&["Ready"]),
        json!([parent, issue(Some("Ready"), 2)]),
    );

    let board = board_from_pages([body.as_str()]).unwrap();

    let children = &card_of(&board, 1).children;
    assert_eq!(children.len(), 1);
    assert_eq!(children[0].number, 2);
    assert_eq!(children[0].item_id, None);
}

#[test]
fn board_from_pages_pull_request_and_draft_have_no_links() {
    let pull = json!({
        "id": "PVTI_pull",
        "isArchived": false,
        "fullDatabaseId": "7",
        "fieldValueByName": null,
        "content": { "title": "A fix", "number": 9, "url": "https://github.com/o/r/pull/9", "labels": { "nodes": [] } }
    });
    let draft = json!({
        "id": "PVTI_draft",
        "isArchived": false,
        "fullDatabaseId": "8",
        "fieldValueByName": null,
        "content": { "title": "Idea" }
    });
    let body = page(Value::Null, json!([pull, draft]));

    let board = board_from_pages([body.as_str()]).unwrap();

    assert_eq!(board.columns[0].cards.len(), 2);
    for card in &board.columns[0].cards {
        assert_eq!(card.parent, None);
        assert!(card.blocked_by.is_empty());
        assert!(card.children.is_empty());
    }
}
