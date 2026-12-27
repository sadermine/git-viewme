use std::collections::HashMap;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::{Board, Card, CardMove, Column, CoreError, GitHub, IssueLink, IssueState, ProjectRef};

/// The app's own column, for items with no status or every item when the project has no
/// `Status` field.
const NO_STATUS: &str = "No status";

/// The app's own column's name when a `Status` option is already named [`NO_STATUS`], so the two
/// columns read differently.
const STATUS_NOT_SET: &str = "Status not set";

const QUERY: &str = r#"
query($owner: String!, $number: Int!, $after: String) {
  repositoryOwner(login: $owner) {
    ... on ProjectV2Owner {
      projectV2(number: $number) {
        id
        url
        field(name: "Status") { ... on ProjectV2SingleSelectField { id options { id name } } }
        items(first: 100, after: $after) {
          pageInfo { hasNextPage endCursor }
          nodes {
            id
            isArchived
            fullDatabaseId
            fieldValueByName(name: "Status") { ... on ProjectV2ItemFieldSingleSelectValue { optionId } }
            content {
              ... on Issue {
                title number url labels(first: 20) { nodes { name } }
                id state
                parent { ...Link }
                blockedBy(first: 50) { nodes { ...Link } }
                subIssues(first: 100) { nodes { ...Link } }
              }
              ... on PullRequest { title number url labels(first: 20) { nodes { name } } }
              ... on DraftIssue { title }
            }
          }
        }
      }
    }
  }
}

fragment Link on Issue { id number title state repository { nameWithOwner } }"#;

const SET_STATUS: &str = r#"
mutation($project: ID!, $item: ID!, $field: ID!, $option: String!) {
  updateProjectV2ItemFieldValue(input: {
    projectId: $project, itemId: $item, fieldId: $field, value: { singleSelectOptionId: $option }
  }) { projectV2Item { id } }
}"#;

impl GitHub {
    pub async fn project_board(&self, project: &ProjectRef) -> Result<Board, CoreError> {
        let pages = self
            .graphql_pages(
                QUERY,
                json!({ "owner": project.owner, "number": project.number }),
                "/data/repositoryOwner/projectV2/items/pageInfo",
            )
            .await?;
        board_from_pages(pages.iter().map(String::as_str))
    }

    /// Moves a card to another column by setting its item's `Status`. This and the sign-in are
    /// the app's only writes to GitHub.
    pub async fn move_card(&self, card_move: &CardMove) -> Result<(), CoreError> {
        self.graphql(SET_STATUS, card_move_request(card_move))
            .await
            .map(drop)
    }
}

/// The variables of the mutation that sets a card's `Status` to the option it moves to.
pub fn card_move_request(card_move: &CardMove) -> Value {
    json!({
        "project": card_move.project_id,
        "item": card_move.item_id,
        "field": card_move.field_id,
        "option": card_move.option_id,
    })
}

/// Groups every page of the project-items GraphQL query into columns. The columns follow the
/// options of the project's `Status` field, with the app's own column first when any item has no
/// status. Each item goes in the column of its option ID, never its option's name, because two
/// options can share a name. The app's column is "No status", or "Status not set" when an option
/// is already named "No status".
/// Archived items are left out, as on GitHub's board.
/// Each parent, blocker and child gets the item ID of its card, found by issue node ID once every
/// page is read, never by number, because two repositories on one project can share a number.
pub fn board_from_pages<'a>(pages: impl IntoIterator<Item = &'a str>) -> Result<Board, CoreError> {
    let mut statuses: Option<Vec<StatusOption>> = None;
    let mut ids: Option<(String, Option<String>)> = None;
    let mut no_status = Vec::new();
    let mut by_status: Vec<Vec<Card>> = Vec::new();
    // Issue node ID to the item ID of its card.
    let mut items = HashMap::new();
    for page in pages {
        let page: Page = serde_json::from_str(page).map_err(|error| {
            CoreError::other(format!("GitHub sent an unexpected project: {error}"))
        })?;
        let project = page
            .data
            .repository_owner
            .and_then(|owner| owner.project_v2)
            .ok_or(CoreError::NotFound)?;
        let field = project.field;
        ids.get_or_insert_with(|| {
            let field_id = field.as_ref().and_then(|field| field.id.clone());
            (project.id, field_id)
        });
        let options = statuses.get_or_insert_with(|| {
            let options = field.and_then(|field| field.options).unwrap_or_default();
            by_status = options.iter().map(|_| Vec::new()).collect();
            options
        });
        for item in project
            .items
            .nodes
            .into_iter()
            .filter(|item| !item.is_archived)
        {
            let status = item.field_value_by_name.and_then(|value| value.option_id);
            if let Some(issue_id) = item.content.as_ref().and_then(|content| content.id.clone()) {
                items.insert(issue_id, item.id.clone());
            }
            let card = card(item.id, item.content, item.full_database_id, &project.url);
            match status.and_then(|id| options.iter().position(|option| option.id == id)) {
                Some(index) => by_status[index].push(card),
                None => no_status.push(card),
            }
        }
    }
    let (project_id, status_field_id) = ids.ok_or(CoreError::NotFound)?;
    let options = statuses.unwrap_or_default();
    // Until here each link's `item_id` holds its issue's node ID.
    for card in by_status.iter_mut().chain([&mut no_status]).flatten() {
        let links = card
            .parent
            .iter_mut()
            .chain(&mut card.blocked_by)
            .chain(&mut card.children);
        for link in links {
            link.item_id = link.item_id.take().and_then(|id| items.get(&id).cloned());
        }
    }
    let mut columns = Vec::with_capacity(options.len() + 1);
    if !no_status.is_empty() {
        let taken = options
            .iter()
            .any(|option| option.name.trim().eq_ignore_ascii_case(NO_STATUS));
        columns.push(Column {
            name: if taken { STATUS_NOT_SET } else { NO_STATUS }.to_owned(),
            option_id: None,
            cards: no_status,
        });
    }
    columns.extend(
        options
            .into_iter()
            .zip(by_status)
            .map(|(option, cards)| Column {
                name: option.name,
                option_id: Some(option.id),
                cards,
            }),
    );
    Ok(Board {
        project_id,
        status_field_id,
        columns,
    })
}

fn card(
    item_id: String,
    content: Option<Content>,
    database_id: Option<String>,
    project_url: &str,
) -> Card {
    // A draft has no page of its own, so its card opens the draft in the project.
    let draft_url = || match database_id {
        Some(id) => format!("{project_url}?pane=issue&itemId={id}"),
        None => project_url.to_owned(),
    };
    match content {
        Some(Content {
            title,
            number: Some(number),
            url: Some(url),
            labels,
            parent,
            blocked_by,
            sub_issues,
            ..
        }) => Card {
            item_id,
            title,
            number: Some(number),
            url,
            labels: labels
                .map(|labels| labels.nodes.into_iter().map(|label| label.name).collect())
                .unwrap_or_default(),
            parent: parent.map(Link::into_issue_link),
            blocked_by: issue_links(blocked_by),
            children: issue_links(sub_issues),
        },
        Some(Content { title, .. }) => Card {
            item_id,
            title,
            number: None,
            url: draft_url(),
            labels: Vec::new(),
            parent: None,
            blocked_by: Vec::new(),
            children: Vec::new(),
        },
        // GitHub sends no content for an item the user may not see.
        None => Card {
            item_id,
            title: "Item you do not have access to".to_owned(),
            number: None,
            url: draft_url(),
            labels: Vec::new(),
            parent: None,
            blocked_by: Vec::new(),
            children: Vec::new(),
        },
    }
}

/// The links GitHub sent, without the `null` it sends for an issue the user may not read.
fn issue_links(links: Option<Links>) -> Vec<IssueLink> {
    links
        .map(|links| {
            links
                .nodes
                .into_iter()
                .flatten()
                .map(Link::into_issue_link)
                .collect()
        })
        .unwrap_or_default()
}

#[derive(Deserialize)]
struct Page {
    data: Data,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Data {
    repository_owner: Option<Owner>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Owner {
    project_v2: Option<Project>,
}

#[derive(Deserialize)]
struct Project {
    id: String,
    url: String,
    field: Option<StatusField>,
    items: Items,
}

#[derive(Deserialize)]
struct StatusField {
    id: Option<String>,
    options: Option<Vec<StatusOption>>,
}

#[derive(Deserialize)]
struct StatusOption {
    id: String,
    name: String,
}

#[derive(Deserialize)]
struct Items {
    nodes: Vec<Item>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    id: String,
    is_archived: bool,
    full_database_id: Option<String>,
    field_value_by_name: Option<StatusValue>,
    content: Option<Content>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StatusValue {
    option_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Content {
    /// The issue's node ID. `None` for a pull request or a draft.
    id: Option<String>,
    title: String,
    number: Option<u32>,
    url: Option<String>,
    labels: Option<Labels>,
    parent: Option<Link>,
    blocked_by: Option<Links>,
    sub_issues: Option<Links>,
}

#[derive(Deserialize)]
struct Links {
    nodes: Vec<Option<Link>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Link {
    id: String,
    number: u32,
    title: String,
    state: LinkState,
    repository: Repository,
}

impl Link {
    /// The link with its issue's node ID in `item_id`, which `board_from_pages` swaps for the
    /// item ID of its card once every page is read.
    fn into_issue_link(self) -> IssueLink {
        IssueLink {
            number: self.number,
            title: self.title,
            state: match self.state {
                LinkState::Open => IssueState::Open,
                LinkState::Closed => IssueState::Closed,
            },
            repository: self.repository.name_with_owner,
            item_id: Some(self.id),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum LinkState {
    Open,
    Closed,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Repository {
    name_with_owner: String,
}

#[derive(Deserialize)]
struct Labels {
    nodes: Vec<Label>,
}

#[derive(Deserialize)]
struct Label {
    name: String,
}
