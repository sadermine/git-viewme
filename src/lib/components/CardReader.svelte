<script lang="ts">
  import * as api from '#lib/api.ts';
  import LoadView from '#lib/components/LoadView.svelte';
  import { opensOnGitHub, otherFields, statusOf } from '#lib/reader.ts';
  import type { Load } from '#lib/session.svelte.ts';
  import { settings } from '#lib/settings.svelte.ts';
  import { wordWrap } from '#lib/settings.ts';
  import type { CardDetail, PullRequestStatus } from '#lib/types.ts';

  let {
    card,
    load,
    onclose,
  }: {
    /** From the board, so the header shows while the rest loads. */
    card: { title: string; number: number | null; url: string };
    load: Load<CardDetail>;
    onclose: () => void;
  } = $props();

  const PULL_STATUS: Record<PullRequestStatus, string> = {
    open: 'Open',
    draft: 'Draft',
    merged: 'Merged',
    closed: 'Closed',
  };

  const formatTime = (iso: string) =>
    new Date(iso).toLocaleString([], { year: 'numeric', month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' });

  /** A link in a body or comment never navigates the window: every anchor's default is cancelled,
   *  and a GitHub link opens in the system browser. */
  function guardLinks(element: HTMLElement) {
    const follow = (event: MouseEvent) => {
      const anchor = (event.target as Element | null)?.closest('a');
      if (anchor === null || anchor === undefined) return;
      event.preventDefault();
      const href = anchor.getAttribute('href');
      if (href !== null && opensOnGitHub(href)) void api.openExternal(href);
    };
    element.addEventListener('click', follow);
    element.addEventListener('auxclick', follow);
    return () => {
      element.removeEventListener('click', follow);
      element.removeEventListener('auxclick', follow);
    };
  }

  function focusClose(element: HTMLElement) {
    element.focus();
  }

  function key(event: KeyboardEvent) {
    if (event.key === 'Escape' && !event.defaultPrevented) {
      event.preventDefault();
      onclose();
    }
  }
</script>

{#snippet people(labels: string[], assignees: string[])}
  {#if labels.length > 0}
    <div class="row">
      <span class="key">Labels</span>
      <span class="labels">{#each labels as label (label)}<span class="label">{label}</span>{/each}</span>
    </div>
  {/if}
  <div class="row">
    <span class="key">Assignees</span>
    <span>{assignees.length > 0 ? assignees.join(', ') : 'None'}</span>
  </div>
{/snippet}

<div class="reader" role="dialog" aria-modal="true" aria-label="{card.title}" tabindex="-1" onkeydown={key}>
  <header>
    <h2>
      <span class="title">{card.title}</span>
      {#if card.number !== null}<span class="number">#{card.number}</span>{/if}
    </h2>
    <button onclick={() => api.openExternal(card.url)}>Open on GitHub</button>
    <button {@attach focusClose} onclick={onclose}>Close</button>
  </header>
  <div class="scroll">
    <LoadView {load}>
      {#snippet children(detail)}
        {@const content = detail.content}
        <div class="content" class:nowrap={!wordWrap(settings.preferences)} {@attach guardLinks}>
          <div class="facts">
            {#if content.kind === 'issue'}
              <div class="row">
                <span class="state {content.state}">{content.state === 'open' ? 'Open' : 'Closed'}</span>
                <span class="muted">opened by {content.author}</span>
              </div>
            {:else if content.kind === 'pull_request'}
              <div class="row">
                <span class="state {content.status}">{PULL_STATUS[content.status]}</span>
                <span class="muted">opened by {content.author}</span>
                <code class="branches">{content.head} → {content.base}</code>
              </div>
            {:else if content.kind === 'draft'}
              <div class="row"><span class="state draft">Draft issue</span></div>
            {:else}
              <p class="muted">You do not have access to this item's content.</p>
            {/if}
            {#if content.kind === 'issue' || content.kind === 'pull_request'}
              {@render people(content.labels, content.assignees)}
            {/if}
            <div class="row">
              <span class="key">Status</span>
              <span>{statusOf(detail.fields) ?? 'Not set'}</span>
            </div>
            {#each otherFields(detail.fields) as field, index (index)}
              <div class="row">
                <span class="key">{field.name}</span>
                <span>{field.value}</span>
              </div>
            {/each}
          </div>
          {#if content.kind !== 'hidden'}
            <!-- RenderedHtml from core's render_markdown: raw HTML shown as text, http and https links only. -->
            <div class="markdown">{@html content.body}</div>
          {/if}
          {#if content.kind === 'issue' || content.kind === 'pull_request'}
            <h3 class="comments-title">{content.comments.length} {content.comments.length === 1 ? 'comment' : 'comments'}</h3>
            {#each content.comments as comment, index (index)}
              <article class="comment">
                <header class="comment-head">
                  <span class="author">{comment.author}</span>
                  <time datetime={comment.created_at}>{formatTime(comment.created_at)}</time>
                </header>
                <!-- RenderedHtml from core's render_markdown. -->
                <div class="markdown">{@html comment.body}</div>
              </article>
            {/each}
          {/if}
        </div>
      {/snippet}
    </LoadView>
  </div>
</div>

<style>
  .reader {
    position: absolute;
    inset: 0;
    z-index: 2;
    display: flex;
    flex-direction: column;
    min-height: 0;
    background: var(--bg);
    outline: none;
  }
  header {
    flex: none;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 12px;
    border-bottom: 1px solid var(--border);
  }
  h2 {
    flex: 1;
    min-width: 0;
    margin: 0;
    overflow: hidden;
    font-size: 14px;
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .number {
    margin-left: 6px;
    color: var(--text-muted);
    font-weight: 400;
  }
  header button {
    flex: none;
    padding: 2px 12px;
    border: 1px solid var(--border);
    border-radius: 4px;
    color: var(--text);
    background: var(--bg);
  }
  header button:hover {
    background: var(--bg-hover);
  }
  .scroll {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;
    overflow: auto;
  }
  .content {
    width: 100%;
    max-width: 860px;
    margin: 0 auto;
    padding: 12px 16px 24px;
  }
  .facts {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding-bottom: 12px;
    border-bottom: 1px solid var(--border);
  }
  .row {
    display: flex;
    align-items: baseline;
    flex-wrap: wrap;
    gap: 8px;
  }
  .key {
    width: 90px;
    flex: none;
    color: var(--text-muted);
  }
  .muted {
    color: var(--text-muted);
  }
  .state {
    padding: 0 8px;
    border-radius: 10px;
    font-size: 12px;
    font-weight: 600;
    color: var(--text-muted);
    background: var(--bg-chrome);
  }
  .state.open {
    color: var(--ok);
    background: var(--bg-ok);
  }
  .state.merged {
    color: var(--accent);
    background: var(--bg-selected);
  }
  .branches {
    font-size: 12px;
  }
  .labels {
    display: inline-flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .label {
    padding: 0 6px;
    border: 1px solid var(--border);
    border-radius: 8px;
    font-size: 11px;
    color: var(--text-muted);
  }
  .comments-title {
    margin: 20px 0 8px;
    font-size: 13px;
  }
  .comment {
    margin-bottom: 10px;
    border: 1px solid var(--border);
    border-radius: 6px;
  }
  .comment-head {
    gap: 8px;
    padding: 4px 10px;
    border-bottom: 1px solid var(--border);
    background: var(--bg-chrome);
  }
  .author {
    font-weight: 600;
  }
  time {
    color: var(--text-muted);
    font-size: 12px;
  }
  .comment .markdown {
    padding: 0 10px;
  }
  .markdown {
    overflow-wrap: anywhere;
    line-height: 1.5;
  }
  .markdown :global(a) {
    color: var(--accent);
  }
  .markdown :global(pre) {
    padding: 8px;
    overflow: auto;
    white-space: pre-wrap;
    border-radius: 4px;
    background: var(--bg-chrome);
  }
  .content.nowrap .markdown :global(pre) {
    white-space: pre;
  }
  .markdown :global(code) {
    font-size: 12px;
  }
  .markdown :global(table) {
    border-collapse: collapse;
  }
  .markdown :global(th),
  .markdown :global(td) {
    padding: 2px 8px;
    border: 1px solid var(--border);
  }
  .markdown :global(blockquote) {
    margin: 0;
    padding-left: 10px;
    border-left: 3px solid var(--border);
    color: var(--text-muted);
  }
</style>
