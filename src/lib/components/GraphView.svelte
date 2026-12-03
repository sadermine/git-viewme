<script lang="ts">
  import type { Snippet } from 'svelte';
  import { blockersLeft, laneKind, laneOf } from '#lib/board.ts';
  import { arrowPath, doneCount, graphCycles, graphEdges, graphLayout, graphMarks, type Rect } from '#lib/graph.ts';
  import type { Board, Card, Column } from '#lib/types.ts';

  let {
    board,
    pending,
    looseShown = $bindable(),
    doneShown,
    onDoneToggle,
    onOpen,
    control,
  }: {
    board: Board;
    /** Cards whose move GitHub has not answered, from ProjectView. */
    pending: Readonly<Record<string, string>>;
    /** Whether the list of cards with no blocked-by links is open. Kept by ProjectView, so a
     *  refresh does not reset it. */
    looseShown: boolean;
    /** Whether the cards in lanes named Done are drawn. Kept by ProjectView, which also focuses the
     *  toggle when a card moved to Done leaves the view. */
    doneShown: boolean;
    /** Turns `doneShown` over, through ProjectView. */
    onDoneToggle: () => void;
    /** Opens the card in ProjectView's reader. */
    onOpen: (card: Card) => void;
    /** ProjectView's Move to control for a card, so every Graph move goes through its `move`. */
    control: Snippet<[Card]>;
  } = $props();

  // Marker IDs are document-wide, and another repository tab can show a Graph at the same time.
  const uid = $props.id();

  const layout = $derived(graphLayout(board, doneShown));
  const edges = $derived(graphEdges(board, doneShown));
  const marks = $derived(graphMarks(board));
  const cycles = $derived(graphCycles(board, doneShown));
  const done = $derived(doneCount(board));
  const width = $derived(layout.placed.reduce((most, each) => Math.max(most, each.column + 1), 0));

  /** The grid the linked cards sit in. The arrows are drawn in its coordinates, inside the same
   *  scrolling element, so a scroll moves cards and arrows together. */
  let grid = $state<HTMLElement | null>(null);
  let size = $state({ width: 0, height: 0 });
  let rects = $state(new Map<string, Rect>());

  /** Reads every linked card's box relative to the grid, in one pass. */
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

  /** The chip class of a lane, by what the lane means to Readiness. */
  function chip(lane: Column | undefined): string {
    if (lane === undefined || lane.option_id === null) return 'plain';
    return laneKind(lane) ?? 'status';
  }

  const ref = (card: Card) => (card.number === null ? card.title : `#${card.number}`);
  const count = (n: number) => `${n} ${n === 1 ? 'card' : 'cards'} with no blocked-by links`;
</script>

{#snippet cardView(card: Card)}
  {@const lane = laneOf(board, card.item_id)}
  {@const mark = marks.get(card.item_id)}
  {@const left = blockersLeft(board, card)}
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
        {#each left as link (`${link.repository}#${link.number}`)}
          {@const away = link.item_id === null || laneOf(board, link.item_id) === undefined}
          <span class="pill warn" title="Blocked by {link.repository}#{link.number} {link.title}">
            waits on #{link.number}{away ? ' · not on this board' : ''}
          </span>
        {/each}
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
      <li><span class="swatch start"></span>Can start now: in Ready, no blocker left</li>
      <li><span class="swatch free"></span>Free to make Ready: in Backlog, no blocker left</li>
      <li>
        <svg width="36" height="10" aria-hidden="true"><path class="arrow" d="M2 5H34" /></svg>
        Blocker to the card waiting on it
      </li>
      <li>
        <svg width="36" height="10" aria-hidden="true"><path class="arrow cleared" d="M2 5H34" /></svg>
        Cleared: the blocker is closed or in Done, or the waiting card is in Done
      </li>
      <li>
        <svg width="36" height="10" aria-hidden="true"><path class="arrow cycle" d="M2 5H34" /></svg>
        Cycle: the cards block each other
      </li>
    </ul>
    <!-- Drawn at 0 too, so it keeps its place and can always take focus from a card moved to Done. -->
    <button class="done-toggle" data-done-toggle aria-pressed={doneShown} onclick={onDoneToggle}>Show Done ({done})</button>
  </div>
  <div class="scroll">
    {#if layout.placed.length === 0}
      <p class="empty">
        {doneShown ? 'No card on this board has a blocked-by link.' : 'No card shown has a blocked-by link while Done cards are hidden.'}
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
    {#if layout.loose.length > 0}
      <section class="loose">
        <button class="loose-toggle" aria-expanded={looseShown} onclick={() => (looseShown = !looseShown)}>
          <svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true">
            <path d={looseShown ? 'M4 6l4 4 4-4' : 'M6 4l4 4-4 4'} fill="none" stroke="currentColor" stroke-width="1.5" />
          </svg>
          {count(layout.loose.length)}
        </button>
        {#if looseShown}
          <div class="loose-cards">
            {#each layout.loose as card (card.item_id)}
              {@render cardView(card)}
            {/each}
          </div>
        {/if}
      </section>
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
  }
  .bar {
    flex: none;
    display: flex;
    align-items: center;
    gap: 6px 20px;
    padding: 8px 12px;
    border-bottom: 1px solid var(--border);
  }
  .legend {
    flex: 1;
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
  /* Styled as the Up next toggle in ProjectView. */
  .done-toggle {
    flex: none;
    padding: 2px 12px;
    border: 1px solid var(--border);
    border-radius: 5px;
    color: var(--text-muted);
    white-space: nowrap;
  }
  .done-toggle:hover {
    background: var(--bg-hover);
  }
  .done-toggle[aria-pressed='true'] {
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
  /* The graph and the list scroll together, both ways. */
  .scroll {
    flex: 1;
    min-height: 0;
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
  .loose {
    margin-top: 24px;
  }
  .loose-toggle {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 0;
    border: none;
    color: var(--text);
    background: none;
    font-weight: 600;
  }
  .loose-cards {
    display: grid;
    grid-template-columns: repeat(auto-fill, 260px);
    gap: 12px;
    margin-top: 8px;
    align-items: start;
  }
  .loose-cards > .card:focus-within {
    z-index: 2;
  }
</style>
