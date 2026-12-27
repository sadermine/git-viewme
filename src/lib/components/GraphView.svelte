<script lang="ts">
  import type { Snippet } from 'svelte';
  import { blockersLeft, childrenLeft, laneKind, laneOf, sameIssue } from '#lib/board.ts';
  import { arrowPath, doneCount, graphCycles, graphEdges, graphLayout, graphMarks, unlinkedCount, type Rect } from '#lib/graph.ts';
  import type { Board, Card, Column, IssueLink } from '#lib/types.ts';

  let {
    board,
    pending,
    doneShown,
    onDoneToggle,
    unlinkedHidden,
    onUnlinkedToggle,
    onOpen,
    control,
  }: {
    board: Board;
    /** Cards whose move GitHub has not answered, from ProjectView. */
    pending: Readonly<Record<string, string>>;
    /** Whether the cards in lanes named Done are drawn. Kept in `Workspace.views`.
     *  ProjectView focuses the toggle when a card moved to Done leaves the view. */
    doneShown: boolean;
    /** Turns `doneShown` over, through ProjectView. */
    onDoneToggle: () => void;
    /** Whether the cards with no blocked-by or child link to another card shown are left out. Kept
     *  in `Workspace.views`, so it outlives the tab. */
    unlinkedHidden: boolean;
    /** Turns `unlinkedHidden` over, through ProjectView. */
    onUnlinkedToggle: () => void;
    /** Opens the card in ProjectView's reader. */
    onOpen: (card: Card) => void;
    /** ProjectView's Move to control for a card, so every Graph move goes through its `move`. */
    control: Snippet<[Card]>;
  } = $props();

  // Marker IDs are document-wide, and another repository tab can show a Graph at the same time.
  const uid = $props.id();

  const layout = $derived(graphLayout(board, doneShown, unlinkedHidden));
  const edges = $derived(graphEdges(board, doneShown));
  const marks = $derived(graphMarks(board));
  const cycles = $derived(graphCycles(board, doneShown));
  const done = $derived(doneCount(board));
  const unlinked = $derived(unlinkedCount(board, doneShown));
  const width = $derived(layout.placed.reduce((most, each) => Math.max(most, each.column + 1), 0));

  /** The grid the cards sit in. The arrows are drawn in its coordinates, inside the same
   *  scrolling element, so a scroll moves cards and arrows together. */
  let grid = $state<HTMLElement | null>(null);
  let size = $state({ width: 0, height: 0 });
  let rects = $state(new Map<string, Rect>());

  /** Reads every card's box relative to the grid, in one pass. */
  function measure() {
    if (grid === null) return;
    const origin = grid.getBoundingClientRect();
    const next = new Map<string, Rect>();
    for (const element of grid.querySelectorAll<HTMLElement>('[data-card]')) {
      const box = element.getBoundingClientRect();
      next.set(element.dataset.card ?? '', {
        x: box.left - origin.left,
        y: box.top - origin.top,
        width: box.width,
        height: box.height,
      });
    }
    rects = next;
    size = { width: grid.offsetWidth, height: grid.offsetHeight };
  }

  // Watches the grid and every card in it, so a changed board, a card that grows or shrinks, a
  // window resize, or a hidden tab shown again moves the arrows with the cards. Observing an element
  // reports its size at once, so this measures after each board change too.
  $effect(() => {
    void layout;
    if (grid === null) return;
    const observer = new ResizeObserver(() => measure());
    observer.observe(grid);
    for (const element of grid.querySelectorAll<HTMLElement>('[data-card]')) observer.observe(element);
    return () => observer.disconnect();
  });

  const arrows = $derived(
    edges.flatMap((edge) => {
      const from = rects.get(edge.from);
      const to = rects.get(edge.to);
      return from === undefined || to === undefined ? [] : [{ ...edge, d: arrowPath(from, to) }];
    }),
  );
  const clearedDrawn = $derived(arrows.some((arrow) => arrow.cleared));

  /** The chip class of a lane, by what the lane means to Readiness. */
  function chip(lane: Column | undefined): string {
    if (lane === undefined || lane.option_id === null) return 'plain';
    return laneKind(lane) ?? 'status';
  }

  const ref = (card: Card) => (card.number === null ? card.title : `#${card.number}`);

  /** Whether a linked issue has no card on the board. */
  const away = (link: IssueLink) => link.item_id === null || laneOf(board, link.item_id) === undefined;

  /** The child pill's tooltip: one line for each child. */
  const childTitle = (kids: IssueLink[]) =>
    kids.map((kid) => `${kid.repository}#${kid.number} ${kid.title}${away(kid) ? ' · not on this board' : ''}`).join('\n');
</script>

{#snippet cardView(card: Card)}
  {@const lane = laneOf(board, card.item_id)}
  {@const mark = marks.get(card.item_id)}
  {@const left = blockersLeft(board, card)}
  {@const kids = childrenLeft(board, card)}
  {@const cycle = cycles.get(card.item_id)}
  <article
    class="card"
    class:start={mark?.kind === 'start'}
    class:free={mark?.kind === 'free'}
    data-card={card.item_id}
    aria-busy={pending[card.item_id] !== undefined}
  >
    <button class="open" title={card.url} onclick={() => onOpen(card)}>
      <span class="head">
        {#if card.number !== null}<span class="number">#{card.number}</span>{/if}
        <span class="chip {chip(lane)}">{lane?.name ?? ''}</span>
      </span>
      <span class="title">{card.title}</span>
      {#if card.parent === null}
        <span class="parent none">No parent</span>
      {:else}
        <span class="parent" title="{card.parent.repository}#{card.parent.number} {card.parent.title}">
          ↳ #{card.parent.number} {card.parent.title}
        </span>
      {/if}
    </button>
    {#if mark !== undefined || left.length > 0 || cycle !== undefined}
      <span class="pills">
        {#if mark?.kind === 'start'}
          <span class="pill ok">{mark.high ? 'can start · high' : 'can start'}</span>
        {:else if mark?.kind === 'free'}
          <span class="pill ok">free to make Ready</span>
        {/if}
        {#each left.filter((link) => !kids.some((kid) => sameIssue(kid, link))) as link (`${link.repository}#${link.number}`)}
          <span class="pill warn" title="Blocked by {link.repository}#{link.number} {link.title}">
            waits on #{link.number}{away(link) ? ' · not on this board' : ''}
          </span>
        {/each}
        {#if kids.length > 0}
          <span class="pill warn" title={childTitle(kids)}>
            waits on {kids.length} child {kids.length === 1 ? 'card' : 'cards'}: {kids.map((kid) => `#${kid.number}`).join(', ')}
          </span>
        {/if}
        {#if cycle !== undefined}
          <span class="pill cycle">cycle with {cycle.map(ref).join(', ')}</span>
        {/if}
      </span>
    {/if}
    {@render control(card)}
  </article>
{/snippet}

<div class="graph">
  <div class="bar">
    <ul class="legend" aria-label="Legend">
      <li><span class="swatch start"></span>Can start now: in Ready, nothing left to wait on</li>
      <li><span class="swatch free"></span>Free to make Ready: in Backlog, nothing left to wait on</li>
      <li>
        <svg width="36" height="10" aria-hidden="true"><path class="arrow" d="M2 5H34" /></svg>
        Blocker or open child card to the card waiting on it
      </li>
      {#if clearedDrawn}
        <li>
          <svg width="36" height="10" aria-hidden="true"><path class="arrow cleared" d="M2 5H34" /></svg>
          Cleared: the blocker or child is closed or in Done, or the waiting card is in Done
        </li>
      {/if}
      <li>
        <svg width="36" height="10" aria-hidden="true"><path class="arrow cycle" d="M2 5H34" /></svg>
        Cycle: the cards wait on each other
      </li>
    </ul>
    <div class="toggles">
      <!-- Drawn at 0 too, so it keeps its place and can always take focus from a card moved to Done. -->
      <button class="toggle" data-done-toggle aria-pressed={doneShown} onclick={onDoneToggle}>Show Done ({done})</button>
      <button class="toggle" aria-pressed={unlinkedHidden} onclick={onUnlinkedToggle}>Hide unlinked ({unlinked})</button>
    </div>
  </div>
  <div class="scroll">
    {#if layout.placed.length === 0}
      <p class="empty">
        {doneShown
          ? 'No card on this board has a blocked-by or child link.'
          : 'No card shown has a blocked-by or child link while Done cards are hidden.'}
      </p>
    {:else}
      <div class="grid" bind:this={grid} style:grid-template-columns="repeat({width}, 260px)">
        <svg class="arrows" width={size.width} height={size.height} aria-hidden="true">
          <defs>
            {#each ['solid', 'cleared', 'cycle'] as kind (kind)}
              <marker id="{uid}-{kind}" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse">
                <path class="tip {kind}" d="M0 0L10 5L0 10z" />
              </marker>
            {/each}
          </defs>
          {#each arrows as arrow (`${arrow.from}>${arrow.to}`)}
            <path
              class="arrow"
              class:cleared={arrow.cleared}
              class:cycle={arrow.cycle}
              d={arrow.d}
              marker-end="url(#{uid}-{arrow.cycle ? 'cycle' : arrow.cleared ? 'cleared' : 'solid'})"
            />
          {/each}
        </svg>
        {#each layout.placed as each (each.card.item_id)}
          <div class="cell" style:grid-column={each.column + 1} style:grid-row={each.row + 1}>
            {@render cardView(each.card)}
          </div>
        {/each}
      </div>
    {/if}
  </div>
</div>

<style>
  .graph {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    overflow-y: auto;
  }
  /* Wraps the toggles onto their own line when the legend would get less than its 320px. wrap-reverse
     puts that line above the legend and makes flex-end the top edge, so Show Done stays under the
     pointer when the Cleared entry adds a legend row. */
  .bar {
    flex: none;
    display: flex;
    flex-wrap: wrap-reverse;
    align-items: flex-end;
    justify-content: flex-end;
    gap: 6px 20px;
    padding: 8px 12px;
    border-bottom: 1px solid var(--border);
  }
  .legend {
    flex: 1 1 320px;
    display: flex;
    flex-wrap: wrap;
    gap: 6px 20px;
    margin: 0;
    padding: 0;
    list-style: none;
    color: var(--text-muted);
    font-size: 12px;
  }
  .legend li {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .toggles {
    flex: none;
    display: flex;
    gap: 6px 20px;
  }
  /* Styled as the Up next toggle in ProjectView. */
  .toggle {
    flex: none;
    padding: 2px 12px;
    border: 1px solid var(--border);
    border-radius: 5px;
    color: var(--text-muted);
    white-space: nowrap;
  }
  .toggle:hover {
    background: var(--bg-hover);
  }
  .toggle[aria-pressed='true'] {
    background: var(--bg-selected);
    color: var(--text);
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
  /* The graph scrolls both ways. In a short window the bar would leave it no room, so it keeps up to
     240px and .graph scrolls the bar away instead. */
  .scroll {
    flex: 1;
    min-height: min(100%, 240px);
    overflow: auto;
    padding: 16px;
  }
  .empty {
    margin: 0 0 16px;
    color: var(--text-muted);
  }
  .grid {
    position: relative;
    display: grid;
    width: max-content;
    column-gap: 72px;
    row-gap: 16px;
    align-items: start;
  }
  .cell {
    position: relative;
    z-index: 1;
    min-width: 0;
  }
  /* Raised while focus is inside, so its open Move to menu is not covered by the card below. */
  .cell:focus-within {
    z-index: 2;
  }
  .card {
    position: relative;
    display: flex;
    flex-direction: column;
    border: 1px solid var(--border);
    border-radius: 5px;
    background: var(--bg);
  }
  .card:hover,
  .card:focus-within {
    border-color: var(--accent);
  }
  .card.start {
    border: 2px solid var(--ok);
  }
  .card.free {
    border-style: dashed;
  }
  .card[aria-busy='true'] {
    opacity: 0.6;
  }
  .open {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 8px 8px 6px;
    border: none;
    background: none;
    text-align: left;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .number {
    color: var(--text-muted);
    font-size: 12px;
  }
  .title {
    overflow-wrap: anywhere;
  }
  .parent {
    overflow: hidden;
    color: var(--text-muted);
    font-size: 12px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .parent.none {
    font-style: italic;
  }
  .chip {
    padding: 0 6px;
    border: 1px solid transparent;
    border-radius: 8px;
    font-size: 11px;
    white-space: nowrap;
  }
  .chip.ready {
    color: var(--ok);
    background: var(--bg-ok);
  }
  .chip.done {
    color: var(--text-muted);
    background: var(--bg-hover);
  }
  .chip.backlog {
    color: var(--text-muted);
    border: 1px dashed var(--border);
  }
  .chip.status {
    color: var(--accent);
    background: var(--bg-selected);
  }
  .chip.plain {
    color: var(--text-muted);
    border-color: var(--border);
  }
  .pills {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    padding: 0 8px 6px;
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
  .pill.warn,
  .pill.cycle {
    color: var(--warn);
    background: var(--bg-warn);
  }
  /* Under the cards and taking no pointer events, so an arrow passing a card goes behind it. */
  .arrows {
    position: absolute;
    top: 0;
    left: 0;
    z-index: 0;
    pointer-events: none;
    overflow: visible;
  }
  .arrow {
    fill: none;
    stroke: var(--text);
    stroke-width: 1.5;
  }
  .arrow.cleared {
    stroke: var(--text-muted);
    stroke-dasharray: 5 4;
  }
  .arrow.cycle {
    stroke: var(--warn);
  }
  .tip.solid {
    fill: var(--text);
  }
  .tip.cleared {
    fill: var(--text-muted);
  }
  .tip.cycle {
    fill: var(--warn);
  }
</style>
