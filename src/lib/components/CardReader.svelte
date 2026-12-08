<script lang="ts">
  import type { Snippet } from 'svelte';
  import * as api from '#lib/api.ts';
  import LoadView from '#lib/components/LoadView.svelte';
  import Markdown from '#lib/components/Markdown.svelte';
  import { otherFields, statusOf } from '#lib/reader.ts';
  import type { Load } from '#lib/session.svelte.ts';
  import type { CardDetail, PullRequestStatus } from '#lib/types.ts';

  let {
    card,
    load,
    onclose,
    status,
    banner,
  }: {
    /** From the board, so the header shows while the rest loads. */
    card: { title: string; number: number | null; url: string };
    load: Load<CardDetail>;
    onclose: () => void;
    /** The Status value, given the fetched one to show when the card is no longer on the board.
     *  The Project view passes it, so every move goes through its `move`. */
    status: Snippet<[string]>;
    /** This card's refused move, if any, pinned under the header. */
    banner: Snippet;
  } = $props();

  const PULL_STATUS: Record<PullRequestStatus, string> = {
    open: 'Open',
    draft: 'Draft',
    merged: 'Merged',
    closed: 'Closed',
  };

  const formatTime = (iso: string) =>
    new Date(iso).toLocaleString([], { year: 'numeric', month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' });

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
    <button data-close {@attach focusClose} onclick={onclose}>Close</button>
  </header>
  {@render banner()}
  <div class="scroll">
    <LoadView {load}>
      {#snippet children(detail)}
        {@const content = detail.content}
        <div class="content">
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
              {@render status(statusOf(detail.fields) ?? 'Not set')}
            </div>
            {#each otherFields(detail.fields) as field, index (index)}
              <div class="row">
                <span class="key">{field.name}</span>
                <span>{field.value}</span>
              </div>
            {/each}
          </div>
          {#if content.kind !== 'hidden'}
            <Markdown html={content.body} />
          {/if}
          {#if content.kind === 'issue' || content.kind === 'pull_request'}
            <h3 class="comments-title">{content.comments.length} {content.comments.length === 1 ? 'comment' : 'comments'}</h3>
            {#each content.comments as comment, index (index)}
              <article class="comment">
                <header class="comment-head">
                  <span class="author">{comment.author}</span>
                  <time datetime={comment.created_at}>{formatTime(comment.created_at)}</time>
                </header>
                <Markdown html={comment.body} />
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
  .comment :global(.markdown) {
    padding: 0 10px;
  }
</style>
