// The domain types of crates/core, as the interface receives them. Field names match the Rust ones.

export type RepoRef = { owner: string; name: string };

export type ProjectRef = { owner: string; number: number; title: string; url: string };

export type Repo = {
  ref: RepoRef;
  default_branch: string | null;
  html_url: string;
  private: boolean;
  linked_projects: ProjectRef[];
};

export type TreeEntryKind = 'file' | 'dir';

export type TreeEntry = { path: string; kind: TreeEntryKind; size: number | null };

export type FileContent =
  | { kind: 'text'; text: string; markdown: RenderedHtml | null }
  | { kind: 'binary'; size: number }
  | { kind: 'too_large'; size: number };

/** An issue a card's issue is linked to. `item_id` is its card on the board, or null when it is
 *  not on it; its lane is read from that card, never stored here. */
export type IssueLink = { number: number; title: string; state: IssueState; repository: string; item_id: string | null };

/** `children` are the issue's sub-issues. `parent` is null, and `blocked_by` and `children` empty,
 *  for a pull request or a draft. */
export type Card = {
  item_id: string;
  title: string;
  number: number | null;
  url: string;
  labels: string[];
  parent: IssueLink | null;
  blocked_by: IssueLink[];
  children: IssueLink[];
};

/** `option_id` is null for the app's own lane of items with no status. */
export type Column = { name: string; option_id: string | null; cards: Card[] };

/** `status_field_id` is null when the project has no Status field, and then no card moves. */
export type Board = { project_id: string; status_field_id: string | null; columns: Column[] };

/** Sets a card's Status to `option_id`. No card moves to the app's own lane. */
export type CardMove = { project_id: string; item_id: string; field_id: string; option_id: string };

export type IssueState = 'open' | 'closed';

export type Issue = {
  number: number;
  title: string;
  author: string;
  labels: string[];
  updated_at: string;
  html_url: string;
};

export type PullRequestState = 'open' | 'closed';

export type PullRequestStatus = 'open' | 'draft' | 'merged' | 'closed';

export type PullRequest = {
  number: number;
  title: string;
  author: string;
  labels: string[];
  head: string;
  base: string;
  status: PullRequestStatus;
  updated_at: string;
  html_url: string;
};

/** HTML that core rendered from GitHub Markdown, with raw HTML shown as text and only http and
 *  https links. The one kind of value the interface renders as HTML. */
export type RenderedHtml = string;

export type CardField = { name: string; value: string };

export type CardComment = { author: string; created_at: string; body: RenderedHtml };

/** `hidden` is an item GitHub sends no content for, because the user may not see it. */
export type CardContent =
  | {
      kind: 'issue';
      title: string;
      number: number;
      state: IssueState;
      author: string;
      labels: string[];
      assignees: string[];
      body: RenderedHtml;
      comments: CardComment[];
    }
  | {
      kind: 'pull_request';
      title: string;
      number: number;
      status: PullRequestStatus;
      author: string;
      labels: string[];
      assignees: string[];
      head: string;
      base: string;
      body: RenderedHtml;
      comments: CardComment[];
    }
  | { kind: 'draft'; title: string; body: RenderedHtml }
  | { kind: 'hidden' };

/** A project item as the card reader shows it. `fields` holds the project's own fields in
 *  GitHub's order, without Title. */
export type CardDetail = { fields: CardField[]; content: CardContent };

export type CardLayout = 'stacked' | 'title_left' | 'title_right';

/** What a link in rendered Markdown does when no approved site matches it. */
export type ExternalLinks = 'nothing' | 'ask' | 'open';

/** The Settings page's choices, saved in settings.json. Core refuses `auto_refresh_minutes`
 *  outside 1 to 1440. `start_folded_lanes` and `start_folded_readiness` name the lanes that start
 *  folded in each Project view mode. */
export type Preferences = {
  card_layout: CardLayout;
  auto_refresh: boolean;
  auto_refresh_minutes: number;
  start_folded_lanes: string[];
  start_folded_readiness: string[];
  markdown_preview: boolean;
  word_wrap: boolean;
  external_links: ExternalLinks;
  /** Host names, or `*.` and a host name, whose `https` links open at once. Lowercase. */
  approved_sites: string[];
};

export type DevicePrompt = { user_code: string; verification_uri: string; expires_in: number };

export type CoreError =
  | { kind: 'unauthorized' }
  | { kind: 'rate_limited'; reset_at: number }
  | { kind: 'network' }
  | { kind: 'not_found' }
  | { kind: 'missing_scope' }
  | { kind: 'forbidden'; message: string }
  | { kind: 'no_client_id' }
  | { kind: 'client_id_rejected' }
  | { kind: 'other'; message: string };

export function repoKey(ref: RepoRef): string {
  return `${ref.owner}/${ref.name}`;
}
