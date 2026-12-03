use serde::Deserialize;
use serde_json::json;

use crate::pulls::{GraphqlAuthor, GraphqlState, Login, head_name};
use crate::{
    CardComment, CardContent, CardDetail, CardField, CoreError, GitHub, IssueState, render_markdown,
};

/// One project item with its fields and content. Only an issue's or pull request's comments page,
/// so a draft or a hidden item is one page.
const QUERY: &str = r"
query($item: ID!, $after: String) {
  node(id: $item) {
    ... on ProjectV2Item {
      fieldValues(first: 50) {
        nodes {
          __typename
          ... on ProjectV2ItemFieldTextValue { text field { ...FieldName } }
          ... on ProjectV2ItemFieldNumberValue { number field { ...FieldName } }
          ... on ProjectV2ItemFieldDateValue { date field { ...FieldName } }
          ... on ProjectV2ItemFieldSingleSelectValue { name field { ...FieldName } }
          ... on ProjectV2ItemFieldIterationValue { title field { ...FieldName } }
        }
      }
      content {
        __typename
        ... on Issue {
          title number state body
          author { login __typename }
          labels(first: 100) { nodes { name } }
          assignees(first: 100) { nodes { login } }
          comments(first: 100, after: $after) { ...Comments }
        }
        ... on PullRequest {
          title number state isDraft body
          author { login __typename }
          labels(first: 100) { nodes { name } }
          assignees(first: 100) { nodes { login } }
          headRefName headRepositoryOwner { login } isCrossRepository baseRefName
          comments(first: 100, after: $after) { ...Comments }
        }
        ... on DraftIssue { title body }
      }
    }
  }
}

fragment FieldName on ProjectV2FieldCommon { name }

fragment Comments on IssueCommentConnection {
  pageInfo { hasNextPage endCursor }
  nodes { author { login __typename } createdAt body }
}
";

/// The field every item has, whose value the content already shows as its title.
const TITLE_FIELD: &str = "Title";

impl GitHub {
    /// The project item `item_id` as the card reader shows it, with every comment.
    pub async fn card_detail(&self, item_id: &str) -> Result<CardDetail, CoreError> {
        let pages = self
            .graphql_pages(
                QUERY,
                json!({ "item": item_id }),
                "/data/node/content/comments/pageInfo",
            )
            .await?;
        card_detail_from_pages(pages.iter().map(String::as_str))
    }
}

/// Builds the reader's card from every page of the card query. The fields and content come from
/// the first page and the comments from every page, in order. Bodies and comments are rendered by
/// `render_markdown`.
pub fn card_detail_from_pages<'a>(
    pages: impl IntoIterator<Item = &'a str>,
) -> Result<CardDetail, CoreError> {
    let mut detail: Option<CardDetail> = None;
    for page in pages {
        let page: Page = serde_json::from_str(page).map_err(|error| {
            CoreError::other(format!("GitHub sent an unexpected card: {error}"))
        })?;
        let item = page.data.node.ok_or(CoreError::NotFound)?;
        match &mut detail {
            None => detail = Some(item.into_detail()),
            Some(detail) => {
                if let (
                    CardContent::Issue { comments, .. } | CardContent::PullRequest { comments, .. },
                    Some(
                        Content::Issue { comments: more, .. }
                        | Content::PullRequest { comments: more, .. },
                    ),
                ) = (&mut detail.content, item.content)
                {
                    comments.extend(more.nodes.into_iter().map(Comment::into_card_comment));
                }
            }
        }
    }
    detail.ok_or(CoreError::NotFound)
}

fn login(author: Option<GraphqlAuthor>) -> String {
    author.map_or_else(|| "ghost".into(), GraphqlAuthor::rest_login)
}

#[derive(Deserialize)]
struct Page {
    data: Data,
}

#[derive(Deserialize)]
struct Data {
    node: Option<Item>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    field_values: FieldValues,
    content: Option<Content>,
}

impl Item {
    fn into_detail(self) -> CardDetail {
        let fields = self
            .field_values
            .nodes
            .into_iter()
            .flatten()
            .filter_map(FieldValue::into_card_field)
            .filter(|field| field.name != TITLE_FIELD)
            .collect();
        let content = match self.content {
            Some(Content::Issue {
                title,
                number,
                state,
                body,
                author,
                labels,
                assignees,
                comments,
            }) => CardContent::Issue {
                title,
                number,
                state: match state {
                    GraphqlIssueState::Open => IssueState::Open,
                    GraphqlIssueState::Closed => IssueState::Closed,
                },
                author: login(author),
                labels: labels.names(),
                assignees: assignees.logins(),
                body: render_markdown(&body),
                comments: comments.into_card_comments(),
            },
            Some(Content::PullRequest {
                title,
                number,
                state,
                is_draft,
                body,
                author,
                labels,
                assignees,
                head_ref_name,
                head_repository_owner,
                is_cross_repository,
                base_ref_name,
                comments,
            }) => CardContent::PullRequest {
                title,
                number,
                status: state.status(is_draft),
                author: login(author),
                labels: labels.names(),
                assignees: assignees.logins(),
                head: head_name(head_ref_name, is_cross_repository, head_repository_owner),
                base: base_ref_name,
                body: render_markdown(&body),
                comments: comments.into_card_comments(),
            },
            Some(Content::DraftIssue { title, body }) => CardContent::Draft {
                title,
                body: render_markdown(&body),
            },
            Some(Content::Other) | None => CardContent::Hidden,
        };
        CardDetail { fields, content }
    }
}

#[derive(Deserialize)]
struct FieldValues {
    nodes: Vec<Option<FieldValue>>,
}

/// The built-in values, such as labels, assignees, repository and milestone, are `Other`: the
/// content already shows them.
#[derive(Deserialize)]
#[serde(tag = "__typename")]
enum FieldValue {
    #[serde(rename = "ProjectV2ItemFieldTextValue")]
    Text {
        text: Option<String>,
        field: FieldName,
    },
    #[serde(rename = "ProjectV2ItemFieldNumberValue")]
    Number {
        number: Option<f64>,
        field: FieldName,
    },
    #[serde(rename = "ProjectV2ItemFieldDateValue")]
    Date {
        date: Option<String>,
        field: FieldName,
    },
    #[serde(rename = "ProjectV2ItemFieldSingleSelectValue")]
    SingleSelect {
        name: Option<String>,
        field: FieldName,
    },
    #[serde(rename = "ProjectV2ItemFieldIterationValue")]
    Iteration {
        title: Option<String>,
        field: FieldName,
    },
    #[serde(other)]
    Other,
}

impl FieldValue {
    fn into_card_field(self) -> Option<CardField> {
        let (value, field) = match self {
            Self::Text { text, field } => (text, field),
            Self::Number { number, field } => (number.map(|number| number.to_string()), field),
            Self::Date { date, field } => (date, field),
            Self::SingleSelect { name, field } => (name, field),
            Self::Iteration { title, field } => (title, field),
            Self::Other => return None,
        };
        Some(CardField {
            name: field.name?,
            value: value?,
        })
    }
}

#[derive(Deserialize)]
struct FieldName {
    name: Option<String>,
}

#[derive(Deserialize)]
#[serde(tag = "__typename")]
enum Content {
    #[serde(rename_all = "camelCase")]
    Issue {
        title: String,
        number: u32,
        state: GraphqlIssueState,
        body: String,
        author: Option<GraphqlAuthor>,
        labels: Labels,
        assignees: Assignees,
        comments: Comments,
    },
    #[serde(rename_all = "camelCase")]
    PullRequest {
        title: String,
        number: u32,
        state: GraphqlState,
        is_draft: bool,
        body: String,
        author: Option<GraphqlAuthor>,
        labels: Labels,
        assignees: Assignees,
        head_ref_name: String,
        head_repository_owner: Option<Login>,
        is_cross_repository: bool,
        base_ref_name: String,
        comments: Comments,
    },
    DraftIssue {
        title: String,
        body: String,
    },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum GraphqlIssueState {
    Open,
    Closed,
}

#[derive(Deserialize)]
struct Labels {
    nodes: Vec<Name>,
}

impl Labels {
    fn names(self) -> Vec<String> {
        self.nodes.into_iter().map(|label| label.name).collect()
    }
}

#[derive(Deserialize)]
struct Name {
    name: String,
}

#[derive(Deserialize)]
struct Assignees {
    nodes: Vec<Login>,
}

impl Assignees {
    fn logins(self) -> Vec<String> {
        self.nodes.into_iter().map(Login::into_login).collect()
    }
}

#[derive(Deserialize)]
struct Comments {
    nodes: Vec<Comment>,
}

impl Comments {
    fn into_card_comments(self) -> Vec<CardComment> {
        self.nodes
            .into_iter()
            .map(Comment::into_card_comment)
            .collect()
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Comment {
    author: Option<GraphqlAuthor>,
    created_at: String,
    body: String,
}

impl Comment {
    fn into_card_comment(self) -> CardComment {
        CardComment {
            author: login(self.author),
            created_at: self.created_at,
            body: render_markdown(&self.body),
        }
    }
}
