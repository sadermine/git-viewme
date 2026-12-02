<script lang="ts">
  import { blockersLeft, laneKey } from '#lib/board.ts';
  import * as api from '#lib/api.ts';
  import { arrowPath, graphEdges, graphMarks, graphRows, type Rect } from '#lib/graph.ts';
  import type { Board } from '#lib/types.ts';

  let { board }: { board: Board } = $props();

  // Marker IDs are document-wide, and another repository tab can show a Graph at the same time.
  const uid = $props.id();

  const rows = $derived(graphRows(board));
  const edges = $derived(graphEdges(board));
  const marks = $derived(graphMarks(board));

  /** The grid the cards sit in. The arrows are drawn in its coordinates, inside the same scrolling
   *  element, so a scroll moves cards and arrows together. */
  let grid = $state<HTMLElement | null>(null);
  let size = $state({ width: 0, height: 0 });
  let rects = $state(new Map<string, Rect>());

  /** Reads every card's box relative to the grid, in one pass. */
  function measure() {
    if (grid === null) return;
    const origin = grid.getBoundingClientRect();
    const next = new Map<string, Rect>();
    for (const element of grid.querySelectorAll<HTMLElement>('[data-graph-card]')) {
      const box = element.getBoundingClientRect();
      next.set(element.dataset.graphCard ?? '', {
        x: box.left - origin.left,
        y: box.top - origin.top,
        width: box.width,
        height: box.height,
      });
    }
    rects = next;
    size = { width: grid.offsetWidth, height: grid.offsetHeight };
  }

  // Effects run after the DOM is updated, so the cards of a changed board are in place.
  $effect(() => {
    void [rows, marks, edges];
    measure();
  });

  // A hidden tab measures zero; showing it, or a change in the window or a card's size, resizes the grid.
  $effect(() => {
    if (grid === null) return;
    const observer = new ResizeObserver(() => measure());
    observer.observe(grid);
    return () => observer.disconnect();
  });

  const arrows = $derived(
    edges.flatMap((edge) => {
      const from = rects.get(edge.from);
      const to = rects.get(edge.to);
      return from === undefined || to === undefined ? [] : [{ ...edge, d: arrowPath(from, to) }];
    }),
  );
</script>

<div class="graph">
  <div class="grid" bind:this={grid} style:grid-template-columns="160px repeat({board.columns.length}, 240px)">
    <div class="corner"></div>
    {#each board.columns as column (laneKey(column))}
      <div class="lane">{column.name} <span class="count">{column.cards.length}</span></div>
    {/each}
    {#each rows as row (row.key)}
      <div class="row-label" title={row.parent === null ? undefined : `${row.parent.repository}#${row.parent.number} ${row.parent.title}`}>
        {#if row.parent === null}
          <span class="none">No parent</span>
        {:else}
          <span class="number">#{row.parent.number}</span>
          <span class="title">{row.parent.title}</span>
        {/if}
      </div>
      {#each row.cells as cell, index (index)}
        <div class="cell">
          {#each cell as card (card.item_id)}
            {@const mark = marks.get(card.item_id)}
            {@const left = blockersLeft(board, card)}
            <!-- data-graph-card, not data-card: focusCard in ProjectView finds a card by data-card. -->
            <button
              class="card"
              class:start={mark?.kind === 'start'}
              class:free={mark?.kind === 'free'}
              data-graph-card={card.item_id}
              title={card.url}
              onclick={() => api.openExternal(card.url)}
            >
              <span class="head">
                {#if card.number !== null}<span class="number">#{card.number}</span>{/if}
                <span class="title">{card.title}</span>
              </span>
              {#if mark !== undefined || left.length > 0}
                <span class="pills">
                  {#if mark?.kind === 'start'}
                    <span class="pill ok">{mark.high ? 'can start · high' : 'can start'}</span>
                  {:else if mark?.kind === 'free'}
                    <span class="pill ok">free to make Ready</span>
                  {/if}
                  {#each left as link (`${link.repository}#${link.number}`)}
                    <span class="pill warn" title="Blocked by {link.repository}#{link.number} {link.title}">waits on #{link.number}</span>
                  {/each}
                </span>
              {/if}
            </button>
          {/each}
        </div>
      {/each}
    {/each}
    <svg class="arrows" width={size.width} height={size.height} aria-hidden="true">
      <defs>
        <marker id="{uid}-open" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse">
          <path class="head-open" d="M0 0L10 5L0 10z" />
        </marker>
        <marker id="{uid}-cleared" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse">
          <path class="head-cleared" d="M0 0L10 5L0 10z" />
        </marker>
      </defs>
      {#each arrows as arrow (`${arrow.from}>${arrow.to}`)}
        <path
          class="arrow"
          class:cleared={arrow.cleared}
          d={arrow.d}
          marker-end="url(#{uid}-{arrow.cleared ? 'cleared' : 'open'})"
        />
      {/each}
    </svg>
  </div>
  <ul class="legend" aria-label="Legend">
    <li><span class="swatch start"></span>Can start now: in Ready, no blocker left</li>
    <li><span class="swatch free"></span>Dashed card: in Backlog, no blocker left, free to make Ready</li>
    <li>
      <svg width="36" height="10" aria-hidden="true"><path class="arrow" d="M2 5H34" /></svg>
      Blocker to the card waiting on it
    </li>
    <li>
      <svg width="36" height="10" aria-hidden="true"><path class="arrow cleared" d="M2 5H34" /></svg>
      Cleared: the blocker is closed or in Done, or the waiting card is in Done
    </li>
  </ul>
</div>

<style>
  .graph {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    overflow: auto;
  }
  .grid {
    position: relative;
    display: grid;
    width: max-content;
    align-items: start;
  }
  .corner,
  .lane {
    position: sticky;
    top: 0;
    z-index: 2;
    padding: 8px 10px;
    border-bottom: 1px solid var(--border);
    background: var(--bg-chrome);
    font-weight: 600;
  }
  .corner {
    left: 0;
    z-index: 3;
  }
  .count {
    margin-left: 4px;
    padding: 0 6px;
    border-radius: 8px;
    color: var(--text-muted);
    background: var(--bg-hover);
    font-size: 12px;
    font-weight: normal;
  }
  .row-label {
    position: sticky;
    left: 0;
    z-index: 2;
    align-self: stretch;
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 10px;
    border-bottom: 1px solid var(--border);
    background: var(--bg-chrome);
    font-size: 12px;
  }
  .row-label .title {
    overflow-wrap: anywhere;
  }
  .none {
    color: var(--text-muted);
    font-style: italic;
  }
  .cell {
    align-self: stretch;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 10px 24px;
    border-bottom: 1px solid var(--border);
  }
  .card {
    position: relative;
    z-index: 1;
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 8px;
    border: 1px solid var(--border);
    border-radius: 5px;
    background: var(--bg);
    text-align: left;
  }
  .card:hover,
  .card:focus-visible {
    border-color: var(--accent);
  }
  .card.start {
    border: 2px solid var(--ok);
  }
  .card.free {
    border-style: dashed;
  }
  .head {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .number {
    color: var(--text-muted);
    font-size: 12px;
  }
  .title {
    overflow-wrap: anywhere;
  }
  .pills {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .pill {
    padding: 0 6px;
    border-radius: 8px;
    font-size: 11px;
  }
  .pill.ok {
    color: var(--ok);
    background: var(--bg-ok);
  }
  .pill.warn {
    color: var(--warn);
    background: var(--bg-warn);
  }
  /* Above the cells and below the cards, so an arrow passing a card goes behind it, and under the
     sticky headers. */
  .arrows {
    position: absolute;
    top: 0;
    left: 0;
    pointer-events: none;
    overflow: visible;
  }
  .arrow {
    fill: none;
    stroke: var(--warn);
    stroke-width: 1.5;
  }
  .arrow.cleared {
    stroke: var(--text-muted);
    stroke-dasharray: 5 4;
  }
  .head-open {
    fill: var(--warn);
  }
  .head-cleared {
    fill: var(--text-muted);
  }
  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 20px;
    margin: 0;
    padding: 10px 12px;
    list-style: none;
    color: var(--text-muted);
    font-size: 12px;
  }
  .legend li {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .swatch {
    width: 22px;
    height: 12px;
    border: 1px solid var(--border);
    border-radius: 3px;
    background: var(--bg);
  }
  .swatch.start {
    border: 2px solid var(--ok);
  }
  .swatch.free {
    border-style: dashed;
  }
</style>
