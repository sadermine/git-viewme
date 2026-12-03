use std::collections::HashSet;

use serde::Deserialize;
use serde_json::json;

use crate::lists::{IssueCache, drop_unlisted, fetch_once};
use crate::{CoreError, GitHub, Issue, IssueState, RepoRef};

/// The numbers of every issue in one state, oldest first. Creation order never changes while the
/// pages load, so no issue moves past a page boundary.
const NUMBERS: &str = r"
query($owner: String!, $name: String!, $states: [IssueState!], $after: String) {
  repository(owner: $owner, name: $name) {
    issues(states: $states, orderBy: { field: CREATED_AT, direction: ASC }, first: 100, after: $after) {
      pageInfo { hasNextPage endCursor }
      nodes { number }
    }
  }
}
";

impl GitHub {
    /// Every issue in the repository with the given state, most recently updated first. Pull
    /// requests are left out. The first call for a state fetches every page. Later calls ask only
    /// for the issues changed since, which costs nothing against the REST limit when none did.
    /// With `recheck`, a list cached before this call first drops every issue GitHub no longer
    /// lists in that state, such as a deleted or transferred one, which spends GraphQL points.
    /// Only a refresh the user asks for passes it. The numbers are read with no cache lock held,
    /// so another state's list is not held up while they page.
    pub async fn list_issues(
        &self,
        repo: &RepoRef,
        state: IssueState,
        recheck: bool,
    ) -> Result<Vec<Issue>, CoreError> {
        let cache = self.issue_cache(repo);
        if recheck {
            let states = match state {
                IssueState::Open => json!(["OPEN"]),
                IssueState::Closed => json!(["CLOSED"]),
            };
            drop_unlisted(&cache, state, async {
                let pages = self
                    .graphql_pages_since(
                        NUMBERS,
                        json!({ "owner": repo.owner, "name": repo.name, "states": states }),
                        "/data/repository/issues/pageInfo",
                    )
                    .await?;
                let numbers =
                    issue_numbers_from_graphql_pages(pages.bodies.iter().map(String::as_str))?;
                Ok::<_, CoreError>((numbers, pages.since))
            })
            .await?;
        }
        fetch_once(&cache, state, async {
            let pages = self
                .get_pages(
                    &["repos", &repo.owner, &repo.name, "issues"],
                    &[
                        ("state", state.as_str()),
                        ("sort", "updated"),
                        ("direction", "desc"),
                        ("per_page", "100"),
                    ],
                )
                .await?;
            let issues = issues_from_pages(pages.bodies.iter().map(String::as_str))?;
            Ok::<_, CoreError>((issues, pages.since))
        })
        .await?;
        let mut cache = cache.lock().await;
        // Right after a full fetch this merges what moved while it paged, and stores the ETag
        // that makes the next switch free.
        self.merge_issue_changes(repo, &mut cache).await?;
        Ok(cache.list(state).unwrap_or_default())
    }

    /// Merges the issues changed since the last fetch, in every state, so one closed since leaves
    /// Open and joins Closed. A deleted or transferred issue is never reported as changed, so it
    /// stays listed until a recheck in `list_issues` drops it.
    async fn merge_issue_changes(
        &self,
        repo: &RepoRef,
        cache: &mut IssueCache,
    ) -> Result<(), CoreError> {
        let since = cache.since().unwrap_or_default().to_owned();
        let changes = self
            .get_changed_pages(
                &["repos", &repo.owner, &repo.name, "issues"],
                &[
                    ("state", "all"),
                    ("since", &since),
                    ("sort", "updated"),
                    ("direction", "desc"),
                    ("per_page", "100"),
                ],
                cache.etag(),
                |_| Ok(true),
            )
            .await?;
        if let Some(pages) = changes {
            cache.merge(issue_changes_from_pages(
                pages.bodies.iter().map(String::as_str),
            )?);
            cache.answered(pages.bodies.len(), pages.since, pages.etag);
        }
        Ok(())
    }
}

/// Turns the bodies of REST issue-list pages into issues, most recently updated first. GitHub's
/// issues endpoint returns pull requests too, and those are left out.
pub fn issues_from_pages<'a>(
    pages: impl IntoIterator<Item = &'a str>,
) -> Result<Vec<Issue>, CoreError> {
    Ok(issues_from_nodes(nodes_from_pages(pages)?)
        .into_iter()
        .map(|(_, issue)| issue)
        .collect())
}

/// Turns the bodies of a change request's pages, asked with `state=all`, into each changed issue
/// with its state now. Pull requests are left out.
pub fn issue_changes_from_pages<'a>(
    pages: impl IntoIterator<Item = &'a str>,
) -> Result<Vec<(IssueState, Issue)>, CoreError> {
    Ok(issues_from_nodes(nodes_from_pages(pages)?))
}

/// Turns the bodies of the issue-number GraphQL query's pages into one set of numbers. A body
/// with no issue list is an error, never an empty set, because an empty set would empty the list.
pub fn issue_numbers_from_graphql_pages<'a>(
    pages: impl IntoIterator<Item = &'a str>,
) -> Result<HashSet<u32>, CoreError> {
    let mut numbers = HashSet::new();
    for page in pages {
        let page: NumbersPage = serde_json::from_str(page).map_err(|error| {
            CoreError::other(format!(
                "GitHub sent an unexpected issue number list: {error}"
            ))
        })?;
        numbers.extend(
            page.data
                .repository
                .issues
                .nodes
                .into_iter()
                .map(|node| node.number),
        );
    }
    Ok(numbers)
}

fn nodes_from_pages<'a>(
    pages: impl IntoIterator<Item = &'a str>,
) -> Result<Vec<IssueNode>, CoreError> {
    let mut nodes = Vec::new();
    for page in pages {
        nodes.extend(parse_page(page)?);
    }
    Ok(nodes)
}

fn parse_page(body: &str) -> Result<Vec<IssueNode>, CoreError> {
    serde_json::from_str(body)
        .map_err(|error| CoreError::other(format!("GitHub sent an unexpected issue list: {error}")))
}

fn issues_from_nodes(nodes: Vec<IssueNode>) -> Vec<(IssueState, Issue)> {
    let mut issues: Vec<(IssueState, Issue)> = nodes
        .into_iter()
        .filter(|node| node.pull_request.is_none())
        .map(|node| {
            let issue = Issue {
                number: node.number,
                title: node.title,
                author: node.user.map_or_else(|| "ghost".into(), |user| user.login),
                labels: node.labels.into_iter().map(|label| label.name).collect(),
                updated_at: node.updated_at,
                html_url: node.html_url,
            };
            (node.state, issue)
        })
        .collect();
    // An issue updated while the pages are fetched can come back on two of them, and the view
    // keys its rows by number. The newer copy is the one kept.
    issues.sort_by(|(_, a), (_, b)| {
        a.number
            .cmp(&b.number)
            .then_with(|| b.updated_at.cmp(&a.updated_at))
    });
    issues.dedup_by_key(|(_, issue)| issue.number);
    issues.sort_by(|(_, a), (_, b)| {
        b.updated_at
            .cmp(&a.updated_at)
            .then_with(|| b.number.cmp(&a.number))
    });
    issues
}

#[derive(Deserialize)]
struct IssueNode {
    number: u32,
    title: String,
    user: Option<Login>,
    labels: Vec<Label>,
    state: IssueState,
    updated_at: String,
    html_url: String,
    pull_request: Option<serde::de::IgnoredAny>,
}

#[derive(Deserialize)]
struct Login {
    login: String,
}

#[derive(Deserialize)]
struct Label {
    name: String,
}

#[derive(Deserialize)]
struct NumbersPage {
    data: NumbersData,
}

#[derive(Deserialize)]
struct NumbersData {
    repository: NumbersRepository,
}

#[derive(Deserialize)]
struct NumbersRepository {
    issues: NumbersConnection,
}

#[derive(Deserialize)]
struct NumbersConnection {
    nodes: Vec<NumberNode>,
}

#[derive(Deserialize)]
struct NumberNode {
    number: u32,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::token::fake;
    use crate::{GitHub, IssueState, RepoRef};

    const FULL_DATE: &str = "Sun, 08 Nov 2026 13:20:05 GMT";
    const CHANGES_DATE: &str = "Sun, 08 Nov 2026 13:25:00 GMT";
    const ETAG: &str = r#""changes-1""#;

    fn repo() -> RepoRef {
        RepoRef {
            owner: "sadermine".into(),
            name: "git-viewme".into(),
        }
    }

    fn issue(number: u32, updated_at: &str) -> serde_json::Value {
        json!({
            "number": number,
            "title": format!("Issue {number}"),
            "user": { "login": "octocat" },
            "labels": [],
            "state": "open",
            "updated_at": updated_at,
            "html_url": format!("https://github.com/sadermine/git-viewme/issues/{number}"),
        })
    }

    /// Queues a full fetch of Open holding #1 and a change answer holding #2, then lists Open.
    async fn list_after_a_full_fetch(github: &GitHub) -> Vec<u32> {
        fake::sign_in();
        fake::queue(
            200,
            &[("date", FULL_DATE)],
            &json!([issue(1, "2026-11-08T10:00:00Z")]).to_string(),
        );
        fake::queue(
            200,
            &[("date", CHANGES_DATE), ("etag", ETAG)],
            &json!([issue(2, "2026-11-08T13:21:00Z")]).to_string(),
        );
        github
            .list_issues(&repo(), IssueState::Open, false)
            .await
            .expect("the list loads")
            .into_iter()
            .map(|issue| issue.number)
            .collect()
    }

    #[tokio::test]
    async fn list_issues_after_a_full_fetch_merges_the_changes_since() {
        let github = GitHub::default();

        assert_eq!(list_after_a_full_fetch(&github).await, [2, 1]);

        let sent = fake::sent();
        assert_eq!(sent.len(), 2);
        assert!(sent[0].url.contains("state=open"), "{}", sent[0].url);
        assert!(
            sent[1]
                .url
                .contains("state=all&since=2026-11-08T13%3A19%3A05Z"),
            "{}",
            sent[1].url
        );
        assert_eq!(sent[1].if_none_match, None);
    }

    #[tokio::test]
    async fn list_issues_again_sends_the_same_url_with_the_etag_and_takes_a_304() {
        let github = GitHub::default();
        let first = list_after_a_full_fetch(&github).await;
        fake::queue(304, &[("date", "Sun, 08 Nov 2026 13:30:00 GMT")], "");

        let again = github.list_issues(&repo(), IssueState::Open, false).await;

        let again: Vec<u32> = again
            .expect("a 304 is an answer")
            .into_iter()
            .map(|issue| issue.number)
            .collect();
        assert_eq!(again, first);
        let sent = fake::sent();
        assert_eq!(sent.len(), 3);
        assert_eq!(sent[2].url, sent[1].url);
        assert_eq!(sent[2].if_none_match.as_deref(), Some(ETAG));
    }
}
