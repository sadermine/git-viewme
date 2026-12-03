use git_viewme_core::{
    CardComment, CardContent, CardField, CoreError, IssueState, PullRequestStatus,
    card_detail_from_pages, render_markdown,
};
use serde_json::Value;

const ISSUE: &str = include_str!("fixtures/card-issue.json");
const ISSUE_PAGE_2: &str = include_str!("fixtures/card-issue-page-2.json");
const PULL_REQUEST: &str = include_str!("fixtures/card-pull-request.json");
const DRAFT: &str = include_str!("fixtures/card-draft.json");

fn field(name: &str, value: &str) -> CardField {
    CardField {
        name: name.into(),
        value: value.into(),
    }
}

fn comments(content: &CardContent) -> &[CardComment] {
    match content {
        CardContent::Issue { comments, .. } | CardContent::PullRequest { comments, .. } => comments,
        other => panic!("no comments on {other:?}"),
    }
}

#[test]
fn card_detail_from_pages_issue_has_its_fields_people_body_and_comments() {
    let detail = card_detail_from_pages([ISSUE]).unwrap();
    assert_eq!(
        detail.fields,
        [
            field("Status", "In progress"),
            field("Estimate", "3"),
            field("Due", "2026-12-01"),
            field("Sprint", "Sprint 4"),
            field("QA", "Per card"),
        ]
    );
    let CardContent::Issue {
        title,
        number,
        state,
        author,
        labels,
        assignees,
        body,
        comments,
    } = detail.content
    else {
        panic!("not an issue: {:?}", detail.content);
    };
    assert_eq!(title, "Show the card in the app");
    assert_eq!(number, 6);
    assert_eq!(state, IssueState::Open);
    assert_eq!(author, "octo-writer");
    assert_eq!(labels, ["feature", "high"]);
    assert_eq!(assignees, ["octo-writer", "octo-helper"]);
    assert_eq!(
        body,
        render_markdown("## Goal\n\nRead a card **without** the browser.")
    );
    let authors: Vec<_> = comments.iter().map(|c| c.author.as_str()).collect();
    assert_eq!(authors, ["octo-helper", "renovate[bot]", "ghost"]);
    assert_eq!(comments[0].created_at, "2026-11-30T10:00:00Z");
    assert_eq!(comments[0].body, render_markdown("First comment."));
}

#[test]
fn card_detail_from_pages_reads_comments_from_every_page_in_order() {
    let detail = card_detail_from_pages([ISSUE, ISSUE_PAGE_2]).unwrap();
    let times: Vec<_> = comments(&detail.content)
        .iter()
        .map(|c| c.created_at.as_str())
        .collect();
    assert_eq!(
        times,
        [
            "2026-11-30T10:00:00Z",
            "2026-11-30T11:00:00Z",
            "2026-11-30T12:00:00Z",
            "2026-12-01T09:00:00Z"
        ]
    );
    // The fields come from the first page alone.
    assert_eq!(detail.fields.len(), 5);
}

#[test]
fn card_detail_from_pages_pull_request_has_head_base_and_draft_or_merged() {
    let detail = card_detail_from_pages([PULL_REQUEST]).unwrap();
    assert_eq!(detail.fields, [field("Status", "Review")]);
    let CardContent::PullRequest {
        number,
        status,
        author,
        head,
        base,
        ref comments,
        ..
    } = detail.content
    else {
        panic!("not a pull request: {:?}", detail.content);
    };
    assert_eq!(number, 120);
    assert_eq!(status, PullRequestStatus::Draft);
    assert_eq!(author, "Copilot");
    assert_eq!(head, "octo-fork:card/6-card-reader");
    assert_eq!(base, "main");
    assert_eq!(comments.len(), 1);

    let mut merged: Value = serde_json::from_str(PULL_REQUEST).unwrap();
    merged["data"]["node"]["content"]["state"] = "MERGED".into();
    merged["data"]["node"]["content"]["isDraft"] = false.into();
    let merged = card_detail_from_pages([merged.to_string().as_str()]).unwrap();
    assert!(matches!(
        merged.content,
        CardContent::PullRequest {
            status: PullRequestStatus::Merged,
            ..
        }
    ));
}

#[test]
fn card_detail_from_pages_draft_has_title_body_and_status() {
    let detail = card_detail_from_pages([DRAFT]).unwrap();
    assert_eq!(detail.fields, [field("Status", "Backlog")]);
    assert_eq!(
        detail.content,
        CardContent::Draft {
            title: "Sketch the reader".into(),
            body: render_markdown("- [ ] one\n- [x] two"),
        }
    );
}

#[test]
fn card_detail_from_pages_item_with_no_content_is_hidden_with_its_fields() {
    let mut hidden: Value = serde_json::from_str(DRAFT).unwrap();
    hidden["data"]["node"]["content"] = Value::Null;
    let detail = card_detail_from_pages([hidden.to_string().as_str()]).unwrap();
    assert_eq!(detail.content, CardContent::Hidden);
    assert_eq!(detail.fields, [field("Status", "Backlog")]);
}

#[test]
fn card_detail_from_pages_comment_with_a_script_has_no_script_element() {
    let detail = card_detail_from_pages([ISSUE]).unwrap();
    let html = comments(&detail.content)[1].body.as_str();
    assert!(!html.contains("<script"), "{html}");
    assert!(!html.contains("<img"), "{html}");
    assert!(html.contains("&lt;script&gt;"), "{html}");
}

#[test]
fn card_detail_from_pages_item_that_is_gone_is_not_found() {
    assert_eq!(
        card_detail_from_pages([r#"{"data":{"node":null}}"#]),
        Err(CoreError::NotFound)
    );
}

#[test]
fn card_detail_serializes_its_content_by_kind_and_html_as_a_string() {
    let detail = card_detail_from_pages([DRAFT]).unwrap();
    let json = serde_json::to_value(&detail).unwrap();
    assert_eq!(json["content"]["kind"], "draft");
    assert!(json["content"]["body"].as_str().unwrap().contains("<li>"));
}
