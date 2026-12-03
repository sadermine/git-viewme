use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use reqwest::header::HeaderMap;
use reqwest::{RequestBuilder, Response, StatusCode, Url};
use serde_json::{Value, json};

use crate::lists::{IssueCache, ListCache, PullRequestCache};
use crate::token::{delete_token, http, send_authorized};
use crate::{CoreError, RepoRef, error_for_graphql, error_for_status};

const API: &str = "https://api.github.com";

/// The one HTTP client every GitHub request goes through. It reads the token from the credential
/// store for each request and deletes it when GitHub answers 401. It also holds the issue and
/// pull request lists fetched so far, so a list already seen is only asked for its changes.
pub struct GitHub {
    pub(crate) http: reqwest::Client,
    /// Moves on at every sign-in, sign-out and 401, and the cached lists are dropped when it
    /// does, so one account never sees another account's lists.
    account: AtomicU64,
    issues: Mutex<Lists<IssueCache>>,
    pulls: Mutex<Lists<PullRequestCache>>,
}

/// One kind of cached list for every repository, for one account. Each repository's cache has its
/// own lock, held across a change request and never across a full fetch, so a list already
/// cached answers while another state pages, and other repositories load freely.
struct Lists<C> {
    account: u64,
    repos: HashMap<RepoRef, Arc<tokio::sync::Mutex<C>>>,
}

impl<C> Default for Lists<C> {
    fn default() -> Self {
        Self {
            account: 0,
            repos: HashMap::new(),
        }
    }
}

/// The pages of a list, with what a later conditional request needs.
pub(crate) struct Pages {
    pub(crate) bodies: Vec<String>,
    /// The first page's `ETag`. GraphQL sends none.
    pub(crate) etag: Option<String>,
    /// One minute before the first page's `Date`, as ISO 8601: GitHub's own clock, never the
    /// local one, with a margin, because asking for changes from too early only repeats some.
    pub(crate) since: String,
}

impl Default for GitHub {
    fn default() -> Self {
        Self {
            http: http(),
            account: AtomicU64::new(0),
            issues: Mutex::default(),
            pulls: Mutex::default(),
        }
    }
}

pub(crate) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

impl GitHub {
    /// Deletes the stored token and drops the cached lists.
    pub fn sign_out(&self) -> Result<(), CoreError> {
        self.account_changed();
        delete_token()
    }

    pub(crate) fn account_changed(&self) {
        self.account.fetch_add(1, Ordering::SeqCst);
    }

    pub(crate) fn issue_cache(&self, repo: &RepoRef) -> Arc<tokio::sync::Mutex<IssueCache>> {
        self.cache(&self.issues, repo)
    }

    pub(crate) fn pull_request_cache(
        &self,
        repo: &RepoRef,
    ) -> Arc<tokio::sync::Mutex<PullRequestCache>> {
        self.cache(&self.pulls, repo)
    }

    /// A fetch still running when the account changes writes to a cache already dropped here.
    fn cache<S, T>(
        &self,
        lists: &Mutex<Lists<ListCache<S, T>>>,
        repo: &RepoRef,
    ) -> Arc<tokio::sync::Mutex<ListCache<S, T>>> {
        let mut lists = lists.lock().unwrap_or_else(PoisonError::into_inner);
        let account = self.account.load(Ordering::SeqCst);
        if lists.account != account {
            lists.repos.clear();
            lists.account = account;
        }
        Arc::clone(lists.repos.entry(repo.clone()).or_default())
    }

    async fn send(&self, request: RequestBuilder) -> Result<Response, CoreError> {
        let request = request
            .header("X-GitHub-Api-Version", "2022-11-28")
            .build()?;
        let response = send_authorized(request).await?;
        let status = response.status();
        if is_answer(status) {
            return Ok(response);
        }
        let headers = response.headers().clone();
        let body = response.text().await.unwrap_or_default();
        let error = error_for_status(status.as_u16(), &headers, now(), &body);
        if error == CoreError::Unauthorized {
            self.account_changed();
            delete_token()?;
        }
        Err(error)
    }

    pub(crate) async fn get(
        &self,
        segments: &[&str],
        query: &[(&str, &str)],
    ) -> Result<String, CoreError> {
        Ok(self
            .send_get(api_url(segments, query))
            .await?
            .text()
            .await?)
    }

    /// Fetches every page of a REST list by following the `next` link in each `Link` header.
    /// GitHub refuses a `page` number past 99 on large lists, so offset paging cannot reach the
    /// end of them.
    pub(crate) async fn get_pages(
        &self,
        segments: &[&str],
        query: &[(&str, &str)],
    ) -> Result<Pages, CoreError> {
        self.get_changed_pages(segments, query, None, |_| Ok(true))
            .await?
            .ok_or_else(|| CoreError::other("GitHub answered 304 to a request with no ETag"))
    }

    /// Like `get_pages`, but sends `etag` as `If-None-Match` and returns `None` when GitHub
    /// answers `304 Not Modified`, which does not count against the REST rate limit. `more` reads
    /// each page and says whether to fetch the next.
    pub(crate) async fn get_changed_pages(
        &self,
        segments: &[&str],
        query: &[(&str, &str)],
        etag: Option<&str>,
        mut more: impl FnMut(&str) -> Result<bool, CoreError>,
    ) -> Result<Option<Pages>, CoreError> {
        let mut request = self.get_request(api_url(segments, query));
        if let Some(etag) = etag {
            request = request.header("If-None-Match", etag);
        }
        let mut response = self.send(request).await?;
        if response.status() == StatusCode::NOT_MODIFIED {
            return Ok(None);
        }
        let etag = header(response.headers(), "etag")?;
        let since = since_from_headers(response.headers())?;
        let mut bodies = Vec::new();
        loop {
            let next = match header(response.headers(), "link")? {
                Some(value) => next_link(&value)?,
                None => None,
            };
            let body = response.text().await?;
            let go_on = more(&body)?;
            bodies.push(body);
            match next {
                Some(next) if go_on => response = self.send_get(next).await?,
                _ => {
                    return Ok(Some(Pages {
                        bodies,
                        etag,
                        since,
                    }));
                }
            }
        }
    }

    async fn send_get(&self, url: Url) -> Result<Response, CoreError> {
        self.send(self.get_request(url)).await
    }

    fn get_request(&self, url: Url) -> RequestBuilder {
        self.http
            .get(url)
            .header("Accept", "application/vnd.github+json")
    }

    /// Runs a GraphQL query or mutation and returns the response body. GitHub reports most
    /// GraphQL failures with status 200 and an `errors` list, so those are mapped here.
    pub(crate) async fn graphql(&self, query: &str, variables: Value) -> Result<String, CoreError> {
        Ok(self.graphql_answer(query, variables).await?.0)
    }

    /// Like `graphql`, with the response's headers.
    async fn graphql_answer(
        &self,
        query: &str,
        variables: Value,
    ) -> Result<(String, HeaderMap), CoreError> {
        let request = self
            .http
            .post(format!("{API}/graphql"))
            .json(&json!({ "query": query, "variables": variables }));
        let response = self.send(request).await?;
        let headers = response.headers().clone();
        let reset_at = headers
            .get("x-ratelimit-reset")
            .and_then(|value| value.to_str().ok()?.parse().ok());
        let body = response.text().await?;
        error_for_graphql(&body, reset_at, now())?;
        Ok((body, headers))
    }

    /// Fetches every page of a paged GraphQL connection and returns their bodies. `page_info`
    /// points at the connection's `pageInfo` inside `data`. It reads no `Date`, so a missing or
    /// unreadable one does not fail it.
    pub(crate) async fn graphql_pages(
        &self,
        query: &str,
        variables: Value,
        page_info: &str,
    ) -> Result<Vec<String>, CoreError> {
        let (bodies, ()) = graphql_page_loop(
            variables,
            page_info,
            |variables| self.graphql_answer(query, variables),
            |_| Ok(()),
        )
        .await?;
        Ok(bodies)
    }

    /// Like `graphql_pages`, with the `since` a later change request starts from, taken from the
    /// first page's `Date`. A first page with no readable `Date` fails it before the second page
    /// is asked for.
    pub(crate) async fn graphql_pages_since(
        &self,
        query: &str,
        variables: Value,
        page_info: &str,
    ) -> Result<Pages, CoreError> {
        let (bodies, since) = graphql_page_loop(
            variables,
            page_info,
            |variables| self.graphql_answer(query, variables),
            since_from_headers,
        )
        .await?;
        Ok(Pages {
            bodies,
            etag: None,
            since,
        })
    }
}

/// Fetches pages through `fetch` until the connection's `pageInfo`, at `page_info` inside each
/// body, says there are no more, passing each page's `endCursor` on as `after`. `first_page`
/// reads the first page's headers before the second page is asked for, so its error costs one
/// request. Returns every body and what `first_page` returned.
async fn graphql_page_loop<T, F, Fut>(
    mut variables: Value,
    page_info: &str,
    mut fetch: F,
    first_page: impl FnOnce(&HeaderMap) -> Result<T, CoreError>,
) -> Result<(Vec<String>, T), CoreError>
where
    F: FnMut(Value) -> Fut,
    Fut: Future<Output = Result<(String, HeaderMap), CoreError>>,
{
    let (mut body, headers) = fetch(variables.clone()).await?;
    let first = first_page(&headers)?;
    let mut bodies = Vec::new();
    loop {
        let info: Value = serde_json::from_str(&body).map_err(|error| {
            CoreError::other(format!("GitHub sent an unreadable response: {error}"))
        })?;
        let info = info.pointer(page_info).cloned().unwrap_or(Value::Null);
        bodies.push(body);
        match (info["hasNextPage"].as_bool(), info["endCursor"].as_str()) {
            (Some(true), Some(cursor)) => variables["after"] = json!(cursor),
            _ => return Ok((bodies, first)),
        }
        body = fetch(variables.clone()).await?.0;
    }
}

fn header(headers: &HeaderMap, name: &str) -> Result<Option<String>, CoreError> {
    headers
        .get(name)
        .map(|value| {
            value
                .to_str()
                .map(str::to_owned)
                .map_err(|_| CoreError::other(format!("GitHub sent an unreadable {name} header")))
        })
        .transpose()
}

/// Whether `send` hands the response back rather than turning it into an error. A `304` answers
/// a conditional request: the list has not changed since the ETag it sent.
fn is_answer(status: StatusCode) -> bool {
    status.is_success() || status == StatusCode::NOT_MODIFIED
}

/// The `since` a fetch stores, from its response's `Date`. The one reader of `Date`, so only a
/// fetch that stores `since` fails without it.
fn since_from_headers(headers: &HeaderMap) -> Result<String, CoreError> {
    let date =
        header(headers, "date")?.ok_or_else(|| CoreError::other("GitHub sent no Date header"))?;
    since_from_date(&date)
}

/// One minute before an HTTP `Date`, as the ISO 8601 that `since` takes.
fn since_from_date(date: &str) -> Result<String, CoreError> {
    let time = httpdate::parse_http_date(date)
        .map_err(|_| CoreError::other(format!("GitHub sent an unreadable Date header: {date}")))?;
    let time = time
        .checked_sub(Duration::from_secs(60))
        .unwrap_or(UNIX_EPOCH);
    Ok(humantime::format_rfc3339_seconds(time).to_string())
}

fn api_url(segments: &[&str], query: &[(&str, &str)]) -> Url {
    let mut url = Url::parse(API).expect("the API base URL parses");
    url.path_segments_mut()
        .expect("the API base URL has a path")
        .extend(segments);
    url.query_pairs_mut().extend_pairs(query);
    url
}

/// The `rel="next"` URL of a `Link` header. A next link that leaves the API is refused rather than
/// followed.
fn next_link(header: &str) -> Result<Option<Url>, CoreError> {
    let Some(target) = header.split(',').find_map(|link| {
        let (target, params) = link.split_once(';')?;
        params
            .split(';')
            .any(|param| param.trim() == r#"rel="next""#)
            .then(|| target.trim().trim_start_matches('<').trim_end_matches('>'))
    }) else {
        return Ok(None);
    };
    let api = Url::parse(API).expect("the API base URL parses");
    match Url::parse(target) {
        Ok(url) if url.origin() == api.origin() => Ok(Some(url)),
        _ => Err(CoreError::other(format!(
            "GitHub sent a next page link outside {API}: {target}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use reqwest::StatusCode;
    use reqwest::header::{DATE, HeaderMap, HeaderValue};
    use serde_json::{Value, json};

    use super::{
        GitHub, graphql_page_loop, is_answer, next_link, since_from_date, since_from_headers,
    };
    use crate::token::fake;
    use crate::{CoreError, IssueState, RepoRef, is_signed_in};

    fn repo() -> RepoRef {
        RepoRef {
            owner: "sadermine".into(),
            name: "git-viewme".into(),
        }
    }

    /// A `GitHub` whose cache holds an Open issue list for `repo()`.
    fn github_with_a_cached_list() -> GitHub {
        let github = GitHub::default();
        github.issue_cache(&repo()).try_lock().unwrap().replace(
            IssueState::Open,
            vec![],
            "2026-11-08T12:00:00Z".into(),
        );
        github
    }

    fn has_cached_list(github: &GitHub) -> bool {
        github
            .issue_cache(&repo())
            .try_lock()
            .unwrap()
            .list(IssueState::Open)
            .is_some()
    }

    fn page(has_next_page: bool, end_cursor: &str) -> String {
        json!({ "data": { "items": { "pageInfo": {
            "hasNextPage": has_next_page,
            "endCursor": end_cursor,
        } } } })
        .to_string()
    }

    #[tokio::test]
    async fn graphql_page_loop_reads_every_page_without_a_readable_date_header() {
        let mut yesterday = HeaderMap::new();
        yesterday.insert(DATE, HeaderValue::from_static("yesterday"));
        let mut unreadable = HeaderMap::new();
        unreadable.insert(DATE, HeaderValue::from_bytes(&[0xFF]).unwrap());
        let first = page(true, "c1");
        let second = page(false, "c2");
        for (case, first_headers) in [
            ("no Date", HeaderMap::new()),
            ("Date: yesterday", yesterday),
            ("Date of byte 0xFF", unreadable),
        ] {
            let pages = graphql_page_loop(
                json!({}),
                "/data/items/pageInfo",
                |variables: Value| {
                    let answer = match variables["after"].as_str() {
                        None => Ok((first.clone(), first_headers.clone())),
                        Some("c1") => Ok((second.clone(), HeaderMap::new())),
                        Some(other) => Err(CoreError::other(format!("asked for after {other}"))),
                    };
                    async move { answer }
                },
                |_| Ok(()),
            )
            .await;
            let (bodies, _) = pages.unwrap_or_else(|error| panic!("{case}: {error:?}"));
            assert_eq!(bodies, [first.clone(), second.clone()], "{case}");
        }
    }

    #[tokio::test]
    async fn graphql_page_loop_reading_since_stops_after_the_first_page_without_a_date() {
        let mut requests = 0;
        let pages = graphql_page_loop(
            json!({}),
            "/data/items/pageInfo",
            |variables: Value| {
                requests += 1;
                let more = variables["after"].is_null();
                let answer = Ok((page(more, "c1"), HeaderMap::new()));
                async move { answer }
            },
            since_from_headers,
        )
        .await;
        assert_eq!(pages, Err(CoreError::other("GitHub sent no Date header")));
        assert_eq!(requests, 1);
    }

    #[test]
    fn cached_lists_are_dropped_when_the_account_changes() {
        let github = GitHub::default();
        let repo = RepoRef {
            owner: "sadermine".into(),
            name: "git-viewme".into(),
        };
        let held = github.issue_cache(&repo);
        held.try_lock()
            .unwrap()
            .replace(IssueState::Open, vec![], "2026-11-08T12:00:00Z".into());
        assert!(
            github
                .issue_cache(&repo)
                .try_lock()
                .unwrap()
                .list(IssueState::Open)
                .is_some()
        );

        github.account_changed();

        assert!(
            github
                .issue_cache(&repo)
                .try_lock()
                .unwrap()
                .list(IssueState::Open)
                .is_none()
        );
    }

    #[test]
    fn sign_out_drops_the_cached_lists_and_the_token() {
        fake::sign_in();
        let github = github_with_a_cached_list();

        assert_eq!(github.sign_out(), Ok(()));

        assert!(!has_cached_list(&github));
        assert_eq!(is_signed_in(), Ok(false));
    }

    #[tokio::test]
    async fn send_answered_401_drops_the_cached_lists_and_the_token() {
        fake::sign_in();
        let github = github_with_a_cached_list();
        fake::queue(401, &[], r#"{"message":"Bad credentials"}"#);

        assert_eq!(
            github.get(&["user"], &[]).await,
            Err(CoreError::Unauthorized)
        );

        assert!(!has_cached_list(&github));
        assert_eq!(is_signed_in(), Ok(false));
    }

    #[tokio::test]
    async fn get_changed_pages_of_an_unchanged_list_is_none_not_an_error() {
        fake::sign_in();
        let github = GitHub::default();
        fake::queue(304, &[("etag", r#""e1""#)], "");

        let changes = github
            .get_changed_pages(
                &["repos", "sadermine", "git-viewme", "issues"],
                &[],
                Some(r#""e1""#),
                |_| Ok(true),
            )
            .await;

        assert!(matches!(changes, Ok(None)), "answered {:?}", changes.err());
        assert_eq!(fake::sent()[0].if_none_match.as_deref(), Some(r#""e1""#));
    }

    #[test]
    fn is_answer_takes_304_not_modified_as_an_answer_not_an_error() {
        assert!(is_answer(StatusCode::NOT_MODIFIED));
        assert!(is_answer(StatusCode::OK));
        for status in [
            StatusCode::MOVED_PERMANENTLY,
            StatusCode::UNAUTHORIZED,
            StatusCode::FORBIDDEN,
            StatusCode::NOT_FOUND,
        ] {
            assert!(!is_answer(status), "{status} answered");
        }
    }

    #[test]
    fn since_from_date_is_one_minute_before_github_date() {
        assert_eq!(
            since_from_date("Sun, 08 Nov 2026 13:20:05 GMT").unwrap(),
            "2026-11-08T13:19:05Z"
        );
    }

    #[test]
    fn since_from_date_refuses_an_unreadable_date() {
        assert!(since_from_date("yesterday").is_err());
    }

    #[test]
    fn since_from_headers_without_a_date_is_an_error() {
        assert_eq!(
            since_from_headers(&HeaderMap::new()),
            Err(CoreError::other("GitHub sent no Date header"))
        );
    }

    #[test]
    fn since_from_headers_is_one_minute_before_github_date() {
        let mut headers = HeaderMap::new();
        headers.insert(
            DATE,
            HeaderValue::from_static("Sun, 08 Nov 2026 13:20:05 GMT"),
        );
        assert_eq!(
            since_from_headers(&headers).unwrap(),
            "2026-11-08T13:19:05Z"
        );
    }

    #[test]
    fn next_link_follows_the_cursor_in_a_link_header() {
        let header = r#"<https://api.github.com/repositories/1/issues?per_page=100&after=Y3Vyc29y>; rel="next", <https://api.github.com/repositories/1/issues?per_page=100&before=Y3Vyc29y>; rel="prev""#;
        let next = next_link(header).unwrap().unwrap();
        assert_eq!(
            next.as_str(),
            "https://api.github.com/repositories/1/issues?per_page=100&after=Y3Vyc29y"
        );
    }

    #[test]
    fn next_link_is_none_on_the_last_page() {
        let header = r#"<https://api.github.com/repositories/1/issues?page=1>; rel="first", <https://api.github.com/repositories/1/issues?before=Y3Vyc29y>; rel="prev""#;
        assert_eq!(next_link(header).unwrap(), None);
    }

    #[test]
    fn next_link_refuses_a_link_outside_the_api() {
        for target in [
            "https://evil.example/issues?after=x",
            "http://api.github.com/issues?after=x",
            "https://api.github.com.evil.example/issues?after=x",
            "https://api.github.com:8443/issues?after=x",
        ] {
            let header = format!(r#"<{target}>; rel="next""#);
            assert!(next_link(&header).is_err(), "followed {target}");
        }
    }
}
