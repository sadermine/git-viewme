use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::Hash;
use std::sync::Arc;

use crate::{Issue, IssueState, PullRequest, PullRequestState};

/// An item of a cached list: an issue or a pull request.
pub trait Listed: Clone + PartialEq {
    fn number(&self) -> u32;
    fn updated_at(&self) -> &str;
}

impl Listed for Issue {
    fn number(&self) -> u32 {
        self.number
    }

    fn updated_at(&self) -> &str {
        &self.updated_at
    }
}

impl Listed for PullRequest {
    fn number(&self) -> u32 {
        self.number
    }

    fn updated_at(&self) -> &str {
        &self.updated_at
    }
}

/// One repository's issue or pull request lists, one per state, kept between fetches so that a
/// list is fetched in full once and only its changes after that.
pub struct ListCache<S, T> {
    lists: HashMap<S, List<T>>,
    since: Option<String>,
    etag: Option<String>,
    /// One gate per state, held across that state's full fetch, so a second call for it waits
    /// for that fetch instead of starting another.
    fetching: HashMap<S, Arc<tokio::sync::Mutex<()>>>,
}

struct List<T> {
    items: BTreeMap<u32, T>,
}

pub type IssueCache = ListCache<IssueState, Issue>;
pub type PullRequestCache = ListCache<PullRequestState, PullRequest>;

impl<S, T> Default for ListCache<S, T> {
    fn default() -> Self {
        Self {
            lists: HashMap::new(),
            since: None,
            etag: None,
            fetching: HashMap::new(),
        }
    }
}

impl<S: Copy + Eq + Hash, T: Listed> ListCache<S, T> {
    /// The cached list for `state`, most recently updated first, or `None` before its first fetch.
    pub fn list(&self, state: S) -> Option<Vec<T>> {
        let mut items: Vec<T> = self.lists.get(&state)?.items.values().cloned().collect();
        items.sort_by(|a, b| {
            b.updated_at()
                .cmp(a.updated_at())
                .then_with(|| b.number().cmp(&a.number()))
        });
        Some(items)
    }

    /// Stores a full fetch of `state`. `since` is the GitHub time the fetch started at, and the
    /// earliest one held is kept, because asking for changes from too early only repeats some.
    /// The ETag goes every time, so the next change request is answered in full: a change merged
    /// while this fetch paged reached no list of `state`, and the ETag would answer it `304`.
    pub fn replace(&mut self, state: S, items: Vec<T>, since: String) {
        let items = items
            .into_iter()
            .map(|item| (item.number(), item))
            .collect();
        self.lists.insert(state, List { items });
        if self.since.as_ref().is_none_or(|held| since < *held) {
            self.since = Some(since);
        }
        self.etag = None;
    }

    /// Merges changed items, each with its state now: it joins that state's list if that list is
    /// cached and leaves every other. Returns whether any list changed.
    pub fn merge(&mut self, changes: impl IntoIterator<Item = (S, T)>) -> bool {
        let mut changed = false;
        for (state, item) in changes {
            for (held, list) in &mut self.lists {
                if *held == state {
                    if list.items.get(&item.number()) != Some(&item) {
                        list.items.insert(item.number(), item.clone());
                        changed = true;
                    }
                } else if list.items.remove(&item.number()).is_some() {
                    changed = true;
                }
            }
        }
        changed
    }

    /// Drops each item of `state`'s list whose number is not in `numbers`, the numbers GitHub
    /// lists in that state now, and touches no other list. Returns whether it dropped any. A drop
    /// also drops the ETag, so the next change request answers in full and puts back an item the
    /// numbers missed because it changed while they were read.
    pub fn retain(&mut self, state: S, numbers: &HashSet<u32>) -> bool {
        let Some(list) = self.lists.get_mut(&state) else {
            return false;
        };
        let before = list.items.len();
        list.items.retain(|number, _| numbers.contains(number));
        let dropped = list.items.len() < before;
        if dropped {
            self.etag = None;
        }
        dropped
    }

    /// The GitHub time to ask for changes after. `None` until a list is fetched.
    pub fn since(&self) -> Option<&str> {
        self.since.as_deref()
    }

    /// Records a change answer to a request whose URL carries `since`. `since` moves on only when
    /// the answer ran past one page, whatever it held, so the next refresh sends the same URL and
    /// its ETag earns the free `304`. Pull requests on the issues endpoint change no list but still
    /// count as pages.
    pub fn answered(&mut self, pages: usize, since: String, etag: Option<String>) {
        if pages > 1 {
            self.advance(since);
        } else {
            self.etag = etag;
        }
    }

    /// Moves `since` on. The stored ETag was for the old `since`, so it goes too.
    pub fn advance(&mut self, since: String) {
        self.since = Some(since);
        self.etag = None;
    }

    /// The ETag of the last change request, sent back so an unchanged list answers `304`.
    pub fn etag(&self) -> Option<&str> {
        self.etag.as_deref()
    }

    pub fn set_etag(&mut self, etag: Option<String>) {
        self.etag = etag;
    }
}

/// Fetches `state` in full with `fetch`, which gives its items and the GitHub time it started
/// at, and stores it, unless `state` is cached already. Returns whether a full fetch of `state`
/// was stored during the call, so `false` means the list was cached before it.
///
/// The fetch runs with only `state`'s gate held, never the cache lock, so a call for a state
/// already cached answers at once. A second call for `state` waits on the gate and then reads
/// the list the first call stored, or fetches it itself when that fetch failed.
pub(crate) async fn fetch_once<S: Copy + Eq + Hash, T: Listed, E>(
    cache: &tokio::sync::Mutex<ListCache<S, T>>,
    state: S,
    fetch: impl Future<Output = Result<(Vec<T>, String), E>>,
) -> Result<bool, E> {
    let gate = {
        let mut held = cache.lock().await;
        if held.lists.contains_key(&state) {
            return Ok(false);
        }
        Arc::clone(held.fetching.entry(state).or_default())
    };
    let _fetching = gate.lock().await;
    if cache.lock().await.lists.contains_key(&state) {
        return Ok(true);
    }
    let (items, since) = fetch.await?;
    cache.lock().await.replace(state, items, since);
    Ok(true)
}

#[cfg(test)]
mod tests {
    use std::future::{Future, poll_fn};
    use std::pin::pin;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::task::Poll;

    use tokio::sync::{Mutex, oneshot};

    use super::{IssueCache, fetch_once};
    use crate::{Issue, IssueState};

    const SINCE: &str = "2026-11-08T12:00:00Z";

    type Fetched = Result<(Vec<Issue>, String), &'static str>;

    /// Polls `future` once, so a test sees whether it is waiting without waiting on it.
    async fn poll_once<F: Future + Unpin>(future: &mut F) -> Poll<F::Output> {
        poll_fn(|context| Poll::Ready(std::pin::Pin::new(&mut *future).poll(context))).await
    }

    /// A fetch that answers once `released` is sent to.
    async fn held(released: oneshot::Receiver<()>) -> Fetched {
        released.await.map_err(|_| "never released")?;
        Ok((vec![], SINCE.into()))
    }

    /// A fetch that records that it ran.
    async fn recorded(ran: &AtomicBool) -> Fetched {
        ran.store(true, Ordering::SeqCst);
        Ok((vec![], SINCE.into()))
    }

    #[tokio::test]
    async fn fetch_once_of_one_state_does_not_hold_up_a_cached_state() {
        let cache = Mutex::new(IssueCache::default());
        cache
            .lock()
            .await
            .replace(IssueState::Open, vec![], SINCE.into());
        let (release, released) = oneshot::channel();
        let mut closed = pin!(fetch_once(&cache, IssueState::Closed, held(released)));
        assert!(poll_once(&mut closed).await.is_pending());

        assert!(cache.try_lock().is_ok());
        let ran = AtomicBool::new(false);
        let mut open = pin!(fetch_once(&cache, IssueState::Open, recorded(&ran)));
        assert_eq!(poll_once(&mut open).await, Poll::Ready(Ok(false)));
        assert!(!ran.load(Ordering::SeqCst));

        release.send(()).unwrap();
        assert_eq!(closed.await, Ok(true));
    }

    #[tokio::test]
    async fn fetch_once_fetches_a_state_once_when_two_calls_ask_for_it_together() {
        let cache = Mutex::new(IssueCache::default());
        let (release, released) = oneshot::channel();
        let mut first = pin!(fetch_once(&cache, IssueState::Closed, held(released)));
        assert!(poll_once(&mut first).await.is_pending());
        let ran = AtomicBool::new(false);
        let mut second = pin!(fetch_once(&cache, IssueState::Closed, recorded(&ran)));
        assert!(poll_once(&mut second).await.is_pending());

        release.send(()).unwrap();
        let (first, second) = tokio::join!(first, second);

        assert_eq!(first, Ok(true));
        assert_eq!(second, Ok(true));
        assert!(!ran.load(Ordering::SeqCst));
        assert!(cache.lock().await.list(IssueState::Closed).is_some());
    }

    #[tokio::test]
    async fn fetch_once_fetches_again_after_a_failed_fetch() {
        let cache = Mutex::new(IssueCache::default());
        let failed = fetch_once(&cache, IssueState::Closed, async {
            Err::<(Vec<Issue>, String), _>("GitHub did not answer")
        })
        .await;
        assert_eq!(failed, Err("GitHub did not answer"));
        assert!(cache.lock().await.list(IssueState::Closed).is_none());

        let ran = AtomicBool::new(false);
        let fetched = fetch_once(&cache, IssueState::Closed, recorded(&ran)).await;

        assert_eq!(fetched, Ok(true));
        assert!(ran.load(Ordering::SeqCst));
        assert!(cache.lock().await.list(IssueState::Closed).is_some());
    }
}
