<script lang="ts">
  import { couldBeReady, pickReason, upNext } from '#lib/board.ts';
  import type { Board } from '#lib/types.ts';

  let { board, selected, onpick }: { board: Board; selected: string | null; onpick: (itemId: string) => void } = $props();

  const picks = $derived(upNext(board));
  const candidates = $derived(couldBeReady(board));
</script>

<!-- Rows carry no data-card: focusCard finds a card by it, and this panel comes first in the view. -->
<aside class="up-next" aria-label="Up next">
  <h3>Up next</h3>
  <p class="note">Ready, no open blockers</p>
  {#if picks.length === 0}
    <p class="empty">Nothing in Ready can start.</p>
  {:else}
    <ol>
      {#each picks as pick, rank (pick.card.item_id)}
        <li>
          <button aria-current={selected === pick.card.item_id ? 'true' : undefined} onclick={() => onpick(pick.card.item_id)}>
            <span class="rank">{rank + 1}</span>
            <span class="body">
              <span class="head">
                {#if pick.card.number !== null}<span class="number">#{pick.card.number}</span>{/if}
                <span class="title">{pick.card.title}</span>
              </span>
              <span class="reason" class:high={pick.high}>{pickReason(pick)}</span>
            </span>
          </button>
        </li>
      {/each}
    </ol>
  {/if}
  <h3>Could be made Ready</h3>
  {#if candidates.length === 0}
    <p class="empty">Nothing in Backlog is unblocked.</p>
  {:else}
    <ul>
      {#each candidates as card (card.item_id)}
        <li>
          <button class="candidate" aria-current={selected === card.item_id ? 'true' : undefined} onclick={() => onpick(card.item_id)}>
            <span class="body">
              <span class="head">
                {#if card.number !== null}<span class="number">#{card.number}</span>{/if}
                <span class="title">{card.title}</span>
              </span>
              <span class="reason">In Backlog, nothing blocks it</span>
            </span>
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</aside>

<style>
  .up-next {
    width: 260px;
    flex: none;
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-height: 0;
    padding: 10px;
    overflow-y: auto;
    border-right: 1px solid var(--border);
    background: var(--bg-chrome);
  }
  h3 {
    margin: 4px 2px 0;
    color: var(--text);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.04em;
    text-transform: uppercase;
  }
  h3 + .note {
    margin-top: -4px;
  }
  .note,
  .empty {
    margin: 0 2px;
    color: var(--text-muted);
    font-size: 12px;
  }
  .empty {
    margin-bottom: 8px;
  }
  ol,
  ul {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin: 0 0 8px;
    padding: 0;
    list-style: none;
  }
  li button {
    display: flex;
    gap: 8px;
    width: 100%;
    padding: 8px;
    border: 1px solid var(--border);
    border-radius: 5px;
    color: var(--text);
    background: var(--bg);
    text-align: left;
  }
  li button:hover {
    border-color: var(--accent);
  }
  li button[aria-current='true'] {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
  .candidate {
    border-style: dashed;
  }
  .rank {
    flex: none;
    color: var(--text-muted);
    font-weight: 600;
  }
  .body {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }
  .head {
    display: flex;
    gap: 6px;
    min-width: 0;
  }
  .number {
    flex: none;
    color: var(--text-muted);
  }
  .title {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .reason {
    overflow: hidden;
    color: var(--text-muted);
    font-size: 12px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .reason.high {
    color: var(--warn);
  }
</style>
