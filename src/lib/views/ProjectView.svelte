<script lang="ts">
  import { tick, untrack } from 'svelte';
  import * as api from '#lib/api.ts';
  import {
    BUILT_IN_TEMPLATE,
    blockersLeft,
    childrenLeft,
    dismissRefusal,
    dragOver,
    isFolded,
    laneKey,
    laneKind,
    laneOf,
    moveTargets,
    notDone,
    placeCard,
    related,
    sameIssue,
    sections,
    seedFolds,
    setViewState,
    statusLabel,
    toggleFold,
    viewState,
    waitingOn,
    withPendingMoves,
    type BoardMode,
    type LaneKind,
    type Related,
    type ViewState,
  } from '#lib/board.ts';
  import CardReader from '#lib/components/CardReader.svelte';
  import LoadView from '#lib/components/LoadView.svelte';
  import Notice from '#lib/components/Notice.svelte';
  import GraphView from '#lib/components/GraphView.svelte';
  import UpNextPanel from '#lib/components/UpNextPanel.svelte';
  import { describeError } from '#lib/errors.ts';
  import { Load, session } from '#lib/session.svelte.ts';
  import { settings } from '#lib/settings.svelte.ts';
  import { cardColumns } from '#lib/settings.ts';
  import type { Board, Card, Column, CoreError } from '#lib/types.ts';
  import type { ViewProps } from '#lib/views.ts';

  let { repo, track, refusals, folds, views }: ViewProps = $props();

  /** Cards whose move GitHub has not answered yet, or answered while a board fetch that began before
   *  the answer is still running, each with the option it is moving to. A second move of the same card waits. */
  let pending = $state<Record<string, string>>({});

  const project = $derived(repo.linked_projects[0] ?? null);
  // A key, so a sidebar refresh that replaces `repo` with an equal one does not reload the board.
  const projectKey = $derived(project === null ? null : `${project.owner}/${project.number}`);
  const board = $derived.by(() => {
    if (projectKey === null) return null;
    const key = projectKey;
    const store = untrack(() => folds);
    const linked = untrack(() => project);
    return linked === null
      ? null
      : new Load('project board', async () => {
          const fetched = await api.projectBoard(linked);
          // After the awaits on purpose: the Load starts this at once, inside this derived, so a read
          // of the folds before the first await would make every toggle reload the board.
          await settings.load();
          const chosen = settings.preferences;
          seedFolds(
            store,
            key,
            chosen === null ? BUILT_IN_TEMPLATE : { lanes: chosen.start_folded_lanes, readiness: chosen.start_folded_readiness },
          );
          return withPendingMoves(fetched, pending);
        });
  });
  /** The card the reader shows, from the board. The board stays mounted, inert, under the reader,
   *  so closing it shows the board at the same scroll position. */
  let reading = $state<{ itemId: string; title: string; number: number | null; url: string } | null>(null);
  const readingId = $derived(reading?.itemId ?? null);
  // Built from the item ID alone, so a board refresh that replaces the card does not reload it.
  const detail = $derived(readingId === null ? null : new Load('card', () => api.cardDetail(readingId)));
  $effect.pre(() => track(() => [board, detail]));
  const projectsUrl = $derived(`https://github.com/${repo.ref.owner}/${repo.ref.name}/projects`);

  // Kept in the workspace, so a refusal that arrives after the tab closed shows when it reopens.
  const failures = $derived(projectKey === null ? [] : (refusals.get(projectKey) ?? []));
  let dragging = $state<string | null>(null);
  let dropTarget = $state<Column | null>(null);
  let menuFor = $state<string | null>(null);

  const MODES = [
    { id: 'lanes', label: 'Lanes' },
    { id: 'readiness', label: 'Readiness' },
    { id: 'graph', label: 'Graph' },
  ] as const satisfies readonly { id: BoardMode; label: string }[];
  // Kept in the workspace, so the mode and the toggles outlive the tab until sign-out; not saved
  // across restarts. The board's load never reads them, or every switch would reload the board.
  const view = $derived(viewState(views, projectKey));
  const mode = $derived(view.mode);
  const upNextShown = $derived(view.upNextShown);
  const doneShown = $derived(view.doneShown);
  const unlinkedHidden = $derived(view.unlinkedHidden);

  function setView(change: Partial<ViewState>) {
    if (projectKey !== null) setViewState(views, projectKey, change);
  }

  /** The card whose links the Readiness view outlines. */
  let selected = $state<string | null>(null);
  /** This view's root. Lookups start here, because another repository tab stays mounted while
   *  hidden and can hold a control with the same lane key or card. */
  let root = $state<HTMLElement | null>(null);

  function clearSelection(event: KeyboardEvent) {
    // A menu's Escape closes the menu only.
    if (event.key === 'Escape' && !event.defaultPrevented) selected = null;
  }

  /** The board on screen, which a refresh may have replaced since a move began. */
  const shown = (): Board | null => (board?.current.state.kind === 'ready' ? board.current.state.value : null);

  /** Moves the card at once and asks GitHub to set its Status. If GitHub refuses, or cannot be
   *  reached, the card goes back to where it was, on whichever board is on screen by then. After a
   *  `network` error GitHub may still have applied the move, so the banner reports the result as
   *  unknown rather than saying the card went back. */
  async function move(value: Board, itemId: string, to: Column, refocus: boolean) {
    const fieldId = value.status_field_id;
    const optionId = to.option_id;
    const from = value.columns.find((column) => column.cards.some((card) => card.item_id === itemId));
    // Captured before the await, so a late answer is recorded in the workspace the move began in.
    const key = projectKey;
    const store = refusals;
    if (key === null || fieldId === null || optionId === null || from === undefined || from === to || pending[itemId]) return;
    const index = from.cards.findIndex((card) => card.item_id === itemId);
    const title = from.cards[index].title;
    placeCard(value, itemId, optionId);
    dismissRefusal(store, key, itemId);
    pending[itemId] = optionId;
    if (refocus) void focusCard(itemId);
    try {
      await api.moveCard({ project_id: value.project_id, item_id: itemId, field_id: fieldId, option_id: optionId });
      if (board?.current.refreshing) await board.refresh();
      delete pending[itemId];
    } catch (error) {
      delete pending[itemId];
      // Recorded before the board is touched: after the tab closed, shown() reads a destroyed view.
      const refusal = { itemId, title, from: from.name, to: to.name, error: api.asCoreError(error) };
      store.set(key, [...(store.get(key) ?? []).filter((each) => each.itemId !== itemId), refusal]);
      const current = shown();
      if (current !== null) placeCard(current, itemId, from.option_id, index);
      if (refusal.error.kind === 'unauthorized') session.lost();
    }
    if (refocus) void focusCard(itemId);
  }

  function failureMessage(error: CoreError): string {
    switch (error.kind) {
      case 'missing_scope':
        return 'Moving cards needs a newer sign-in than this one. Sign in again to move cards.';
      case 'forbidden':
        return `You may not have write access to this project. GitHub said: ${error.message}`;
      default:
        return describeError(error, 'project board');
    }
  }

  /** Folds or opens a lane in the current mode, then focuses the lane's other control, so the
   *  focus does not drop to the page with the button that was pressed. */
  async function toggle(column: Column) {
    if (mode === 'graph' || projectKey === null) return;
    const key = laneKey(column);
    toggleFold(folds, projectKey, mode, key);
    stripFocusFor = null;
    await tick();
    const selector = `[data-strip="${CSS.escape(key)}"], [data-fold="${CSS.escape(key)}"]`;
    root?.querySelector<HTMLElement>(selector)?.focus();
  }

  /** Selects a card picked in the Up next panel and scrolls it into view, opening its lane when the
   *  lane is folded. Focus stays on the panel row. */
  async function pick(value: Board, itemId: string) {
    selected = itemId;
    const lane = laneOf(value, itemId);
    if (lane !== undefined && projectKey !== null && isFolded(folds.get(projectKey), 'readiness', lane)) {
      toggleFold(folds, projectKey, 'readiness', laneKey(lane));
      stripFocusFor = null;
    }
    await tick();
    root?.querySelector<HTMLElement>(`[data-card="${CSS.escape(itemId)}"]`)?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  }

  /** The card whose move gave a strip, or the Graph's Show Done toggle, its focus, if any. */
  let stripFocusFor: string | null = null;

  /** Focuses the card's Move to button, or its lane name in the Graph, or, when the card has no
   *  lane left to go to and so neither button, its open button, unless the user has since focused
   *  something else. A card moved into a lane folded to a strip, or to Done while the Graph hides
   *  Done cards, is not on screen, so that lane's strip button, or the Graph's Show Done toggle,
   *  takes the focus, and gives it back to the card when a refused move puts the card back on
   *  screen. A strip or toggle the user focused is something else, so only the stand-in focus given
   *  for this card is taken back. */
  async function focusCard(itemId: string) {
    await tick();
    const active = document.activeElement;
    if (active !== null && active !== document.body && !((active.hasAttribute('data-strip') || active.hasAttribute('data-done-toggle')) && stripFocusFor === itemId)) return;
    if (root === null) return;
    const card = root.querySelector<HTMLElement>(`[data-card="${CSS.escape(itemId)}"]`);
    if (card === null) {
      const value = shown();
      const lane = value === null ? undefined : laneOf(value, itemId);
      if (lane === undefined) return;
      stripFocusFor = itemId;
      // Only one mode is mounted: the lanes have strips and no toggle, the Graph a toggle and no strip.
      (root.querySelector<HTMLElement>(`[data-strip="${CSS.escape(laneKey(lane))}"]`) ?? root.querySelector<HTMLElement>('[data-done-toggle]'))?.focus();
      return;
    }
    stripFocusFor = null;
    (card.querySelector<HTMLElement>('[data-move]') ?? card.querySelector<HTMLElement>('.open'))?.focus();
  }

  function openCard(card: Card) {
    menuFor = null;
    reading = { itemId: card.item_id, title: card.title, number: card.number, url: card.url };
  }

  /** Closes the reader and gives the focus back to the card's open button. A card the reader moved
   *  into a folded lane, or to Done while the Graph hides Done cards, is not on screen, so
   *  `focusCard` gives the focus to that lane's strip or the Show Done toggle instead. */
  async function closeCard() {
    const itemId = reading?.itemId;
    reading = null;
    menuFor = null;
    await tick();
    if (itemId === undefined) return;
    const open = root?.querySelector<HTMLElement>(`[data-card="${CSS.escape(itemId)}"] .open`);
    if (open) open.focus();
    else void focusCard(itemId);
  }

  /** Keeps the focus on the reader's Status button, or on its Close button when a move left the card
   *  no lane to go to and so no Status button, unless the user has focused something else. */
  async function focusStatus() {
    await tick();
    const active = document.activeElement;
    if (active !== null && active !== document.body) return;
    (root?.querySelector<HTMLElement>('[data-status]') ?? root?.querySelector<HTMLElement>('[data-close]'))?.focus();
  }

  /** Closes the reader's Status menu and puts the focus back on its button. */
  function closeStatusMenu() {
    menuFor = null;
    void focusStatus();
  }

  function closeMenu(itemId: string) {
    menuFor = null;
    void focusCard(itemId);
  }

  function focusFirstItem(menu: HTMLElement) {
    menu.querySelector<HTMLElement>('[role="menuitem"]')?.focus();
  }

  /** A menu's keys: Escape calls `close`, and the arrow keys move between its items. */
  function menuKey(event: KeyboardEvent, close: () => void) {
    const items = [...(event.currentTarget as HTMLElement).querySelectorAll<HTMLElement>('[role="menuitem"]')];
    const at = items.indexOf(document.activeElement as HTMLElement);
    if (event.key === 'Escape') {
      event.preventDefault();
      close();
    } else if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();
      const step = event.key === 'ArrowDown' ? 1 : -1;
      items.at(Math.max(at + step, -1) % items.length)?.focus();
    }
  }

  function leaveMenu(event: FocusEvent) {
    const wrapper = event.currentTarget as HTMLElement;
    if (!wrapper.contains(event.relatedTarget as Node | null)) menuFor = null;
  }

  function startDrag(event: DragEvent, itemId: string) {
    dragging = itemId;
    menuFor = null;
    if (event.dataTransfer) {
      event.dataTransfer.effectAllowed = 'move';
      event.dataTransfer.setData('text/plain', itemId);
    }
  }

  function endDrag() {
    dragging = null;
    dropTarget = null;
  }

  function dragOverLane(event: DragEvent, column: Column) {
    if (dragOver(event, dragging, column)) dropTarget = column;
  }

  function dragLeave(event: DragEvent, column: Column) {
    const lane = event.currentTarget as HTMLElement;
    if (dropTarget === column && !lane.contains(event.relatedTarget as Node | null)) dropTarget = null;
  }

  function drop(event: DragEvent, value: Board, column: Column) {
    event.preventDefault();
    const itemId = dragging;
    endDrag();
    if (itemId !== null) void move(value, itemId, column, false);
  }
</script>

<svelte:window onkeydown={clearSelection} />

{#snippet chevron(folded: boolean)}
  <svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true">
    <path
      d={folded ? 'M6 4l4 4-4 4' : 'M4 6l4 4 4-4'}
      fill="none"
      stroke="currentColor"
      stroke-width="1.5"
      stroke-linecap="round"
      stroke-linejoin="round"
    />
  </svg>
{/snippet}

{#snippet moveControl(value: Board, targets: Column[], card: Card)}
  {@const busy = pending[card.item_id] !== undefined}
  {#if targets.length > 0 || busy}
    <div class="move" role="presentation" onfocusout={leaveMenu}
      onkeydown={(event) => { if (menuFor === card.item_id) menuKey(event, () => closeMenu(card.item_id)); }}
    >
      <button
        class="move-button"
        data-move={card.item_id}
        aria-haspopup="menu"
        aria-expanded={menuFor === card.item_id}
        aria-disabled={busy}
        onclick={() => {
          if (!busy) menuFor = menuFor === card.item_id ? null : card.item_id;
        }}
      >
        {busy ? 'Moving…' : 'Move to'}
      </button>
      {#if menuFor === card.item_id}
        <div
          class="menu"
          role="menu"
          tabindex="-1"
          aria-label="Move {card.title} to"
          {@attach focusFirstItem}
        >
          {#each targets as target (target.option_id)}
            <button
              role="menuitem"
              onclick={() => {
                menuFor = null;
                void move(value, card.item_id, target, true);
              }}>{target.name}</button
            >
          {/each}
        </div>
      {/if}
    </div>
  {/if}
{/snippet}

<!-- The card reader's Status: the card's lane on the board on screen, and a menu of the lanes Move
     to offers, moved through `move`. Plain text when there is no lane to go to, and the fetched
     value when a refresh took the card off the board. -->
{#snippet statusControl(value: Board, itemId: string, fallback: string)}
  {@const lane = laneOf(value, itemId)}
  {@const targets = lane === undefined ? [] : moveTargets(value, lane)}
  {@const busy = pending[itemId] !== undefined}
  {@const key = `reader:${itemId}`}
  {#if lane === undefined}
    <span>{fallback}</span>
  {:else if targets.length === 0 && !busy}
    <span>{lane.name}</span>
  {:else}
    <!-- Escape here closes an open menu only, even from the button, so the reader stays open. -->
    <div
      class="status"
      role="presentation"
      onfocusout={leaveMenu}
      onkeydown={(event) => {
        if (menuFor === key) menuKey(event, closeStatusMenu);
      }}
    >
      <button
        class="status-button"
        data-status
        aria-haspopup="menu"
        aria-expanded={menuFor === key}
        aria-disabled={busy}
        aria-label={statusLabel(lane.name, busy)}
        onclick={() => {
          if (!busy) menuFor = menuFor === key ? null : key;
        }}
      >
        <span>{lane.name}</span>
        {#if busy}<span class="moving">Moving…</span>{:else}{@render chevron(false)}{/if}
      </button>
      {#if menuFor === key}
        {@const title = lane.cards.find((each) => each.item_id === itemId)?.title ?? ''}
        <div class="menu" role="menu" tabindex="-1" aria-label="Move {title} to" {@attach focusFirstItem}>
          {#each targets as target (target.option_id)}
            <button
              role="menuitem"
              onclick={async () => {
                menuFor = null;
                void focusStatus();
                // The card is on the inert board under the reader, so focusCard is not asked.
                await move(value, itemId, target, false);
                void focusStatus();
              }}>{target.name}</button
            >
          {/each}
        </div>
      {/if}
    </div>
  {/if}
{/snippet}

<!-- A Graph card's lane name, and the button that moves the card: a menu of the lanes Move to offers,
     moved through `move`. Plain text when there is no lane to go to. -->
{#snippet laneControl(value: Board, card: Card)}
  {@const lane = laneOf(value, card.item_id)}
  {@const targets = lane === undefined ? [] : moveTargets(value, lane)}
  {@const busy = pending[card.item_id] !== undefined}
  {@const kind = lane === undefined || lane.option_id === null ? 'plain' : (laneKind(lane) ?? 'status')}
  {#if lane === undefined || (targets.length === 0 && !busy)}
    <span class="chip {kind}">{lane?.name ?? ''}</span>
  {:else}
    <div
      class="lane-control"
      role="presentation"
      onfocusout={leaveMenu}
      onkeydown={(event) => {
        if (menuFor === card.item_id) menuKey(event, () => closeMenu(card.item_id));
      }}
    >
      <button
        class="chip {kind}"
        data-move={card.item_id}
        aria-haspopup="menu"
        aria-expanded={menuFor === card.item_id}
        aria-disabled={busy}
        aria-label={statusLabel(lane.name, busy)}
        onclick={() => {
          if (!busy) menuFor = menuFor === card.item_id ? null : card.item_id;
        }}
      >
        <span class="lane-name">{lane.name}</span>
        {#if busy}<span class="lane-moving">Moving…</span>{:else}{@render chevron(false)}{/if}
      </button>
      {#if menuFor === card.item_id}
        <div
          class="menu"
          role="menu"
          tabindex="-1"
          aria-label="Move {card.title} to"
          {@attach focusFirstItem}
        >
          {#each targets as target (target.option_id)}
            <button
              role="menuitem"
              onclick={() => {
                menuFor = null;
                void move(value, card.item_id, target, true);
              }}>{target.name}</button
            >
          {/each}
        </div>
      {/if}
    </div>
  {/if}
{/snippet}

<!-- The card reader's line of Workspace.refusals, pinned under its header. Dismiss drops this card's
     line alone, so it leaves the board's banner too. -->
{#snippet readerRefusal(itemId: string)}
  {@const refusal = failures.find((each) => each.itemId === itemId)}
  {#if refusal !== undefined}
    <div class="failure pinned" role="alert">
      <div class="lines">
        {#if refusal.error.kind === 'network'}
          <p>May or may not have moved to {refusal.to}. GitHub could not be reached, so the result of the move is unknown. Press Refresh (F5) to see its lane.</p>
        {:else}
          <p>Went back to {refusal.from}. {failureMessage(refusal.error)}</p>
        {/if}
      </div>
      {#if refusal.error.kind === 'missing_scope'}
        <button onclick={() => session.signOut()}>Sign out and sign in again</button>
      {/if}
      <button
        onclick={() => {
          if (projectKey !== null) dismissRefusal(refusals, projectKey, itemId);
          void focusStatus();
        }}>Dismiss</button
      >
    </div>
  {/if}
{/snippet}

{#snippet labels(card: Card, free: boolean)}
  {#if card.labels.length > 0 || free}
    <span class="labels">
      {#if free}<span class="pill ok">✓ No blockers</span>{/if}
      {#each card.labels as label (label)}<span class="label">{label}</span>{/each}
    </span>
  {/if}
{/snippet}

{#snippet cardView(
  value: Board,
  targets: Column[],
  card: Card,
  kind: LaneKind | null,
  waits: Map<string, Card[]>,
  near: Related,
  selectedName: string,
)}
  {@const busy = pending[card.item_id] !== undefined}
  {@const readiness = mode === 'readiness'}
  {@const left = readiness ? blockersLeft(value, card) : []}
  {@const kids = readiness ? childrenLeft(value, card) : []}
  {@const unblocked = readiness ? (waits.get(card.item_id) ?? []) : []}
  {@const blocker = readiness && near.blockers.has(card.item_id)}
  {@const waiting = readiness && near.waiting.has(card.item_id)}
  {@const free = readiness && kind === 'backlog' && left.length === 0}
  {@const columns = cardColumns(settings.preferences?.card_layout ?? 'stacked')}
  <article
    class="card"
    data-card={card.item_id}
    class:readiness
    class:dragging={dragging === card.item_id}
    class:selected={readiness && selected === card.item_id}
    class:blocker
    class:waiting
    class:start={readiness && kind === 'ready' && left.length === 0}
    class:held={readiness && (kind === 'backlog' || kind === 'ready') && left.length > 0}
    aria-busy={busy}
    draggable={targets.length > 0 && !busy}
    onpointerdown={() => {
      if (readiness) selected = card.item_id;
    }}
    onfocusin={() => {
      if (readiness) selected = card.item_id;
    }}
    ondragstart={(event) => startDrag(event, card.item_id)}
    ondragend={endDrag}
  >
    {#if blocker}
      <span class="tag">blocks {selectedName}</span>
    {:else if waiting}
      <span class="tag">waits on {selectedName}</span>
    {/if}
    {#if columns.length === 1}
      <button class="open" title={card.url} onclick={() => openCard(card)}>
        <span class="title">{card.title}</span>
        {#if card.number !== null}<span class="number">#{card.number}</span>{/if}
        {@render labels(card, free)}
      </button>
    {:else}
      <!-- The parts render in cardColumns' order, so Tab follows what is on screen. -->
      <div class="sides">
        {#each columns as parts, index (index)}
          <div class="part" class:main={parts.includes('open')}>
            {#each parts as part (part)}
              {#if part === 'open'}
                <button class="open" title={card.url} onclick={() => openCard(card)}>
                  {#if card.number !== null}<span class="number">#{card.number}</span>{/if}
                  <span class="title">{card.title}</span>
                </button>
              {:else if part === 'move'}
                {@render moveControl(value, targets, card)}
              {:else}
                {@render labels(card, free)}
              {/if}
            {/each}
          </div>
        {/each}
      </div>
    {/if}
    {#if readiness}
      {#if card.parent !== null || left.length > 0 || unblocked.length > 0}
        <ul class="links">
          {#if card.parent !== null}
            <li title="Parent: {card.parent.repository}#{card.parent.number} {card.parent.title}">
              ↳ #{card.parent.number} {card.parent.title}
            </li>
          {/if}
          {#each left as link (`${link.repository}#${link.number}`)}
            {@const child = kids.some((kid) => sameIssue(kid, link))}
            <li class="pill warn" title="{child ? 'Child card' : 'Blocked by'} {link.repository}#{link.number} {link.title}">
              ⏳ #{link.number} · {(link.item_id === null ? undefined : laneOf(value, link.item_id)?.name) ?? 'not on this board'}
            </li>
          {/each}
          {#each unblocked as other (other.item_id)}
            <li class="pill ok" title="Unblocks {other.title}">unblocks #{other.number ?? other.title}</li>
          {/each}
        </ul>
      {/if}
    {/if}
    {#if columns.length === 1}
      {@render moveControl(value, targets, card)}
    {/if}
  </article>
{/snippet}

{#if board === null}
  <Notice title="No project linked to {repo.ref.name}">
    <button class="link" onclick={() => api.openExternal(projectsUrl)}>Open its projects on GitHub</button>
  </Notice>
{:else}
  <LoadView load={board}>
    {#snippet children(value)}
      <div class="project" bind:this={root}>
        <div class="under" inert={reading !== null}>
          <div class="toolbar">
            {#if project !== null}<h2 class="project-title">{project.title}</h2><span class="not-done">· {notDone(value)} not done</span>{/if}
            {#if mode === 'readiness'}
              <button class="toggle" aria-pressed={upNextShown} onclick={() => setView({ upNextShown: !upNextShown })}>Up next</button>
            {/if}
            <div class="modes" role="group" aria-label="Board view">
              {#each MODES as option (option.id)}
                <button class:on={mode === option.id} aria-pressed={mode === option.id} onclick={() => setView({ mode: option.id })}>
                  {option.label}
                </button>
              {/each}
            </div>
          </div>
          {#if failures.length > 0}
            <div class="failure" role="alert">
              <div class="lines">
                {#each failures as refusal (refusal.itemId)}
                  {#if refusal.error.kind === 'network'}
                    <p>"{refusal.title}" may or may not have moved. GitHub could not be reached, so the result of the move is unknown. Press Refresh (F5) to see its lane.</p>
                  {:else}
                    <p>"{refusal.title}" went back to its lane. {failureMessage(refusal.error)}</p>
                  {/if}
                {/each}
              </div>
              {#if failures.some((each) => each.error.kind === 'missing_scope')}
                <button onclick={() => session.signOut()}>Sign out and sign in again</button>
              {/if}
              <button onclick={() => projectKey !== null && refusals.delete(projectKey)}>Dismiss</button>
            </div>
          {/if}
          {#if value.columns.length === 0}
            <Notice title="This project has no items." />
          {:else if mode === 'graph'}
            <GraphView
              board={value}
              {pending}
              {doneShown}
              onOpen={openCard}
              onDoneToggle={() => {
                setView({ doneShown: !doneShown });
                stripFocusFor = null;
              }}
              {unlinkedHidden}
              onUnlinkedToggle={() => setView({ unlinkedHidden: !unlinkedHidden })}
            >
              {#snippet control(card: Card)}
                {@render laneControl(value, card)}
              {/snippet}
            </GraphView>
          {:else}
            {@const readiness = mode === 'readiness'}
            {@const waits = readiness ? waitingOn(value) : new Map<string, Card[]>()}
            {@const near = related(value, readiness ? selected : null)}
            {@const chosen = selected === null ? undefined : laneOf(value, selected)?.cards.find((each) => each.item_id === selected)}
            {@const selectedName = chosen === undefined ? '' : chosen.number === null ? chosen.title : `#${chosen.number}`}
            <div class="board-row">
              {#if readiness && upNextShown}
                <UpNextPanel board={value} {selected} onpick={(itemId) => pick(value, itemId)} />
              {/if}
              <div class="board">
                {#each value.columns as column (laneKey(column))}
                  {@const targets = moveTargets(value, column)}
                  {@const kind = laneKind(column)}
                  {#if isFolded(folds.get(projectKey ?? ''), readiness ? 'readiness' : 'lanes', column)}
                    {@const inside = (ids: Set<string>) => column.cards.some((each) => ids.has(each.item_id))}
                    {@const blocker = readiness && inside(near.blockers)}
                    <section
                      class="column strip"
                      class:target={dropTarget === column}
                      class:blocker
                      class:waiting={readiness &&
                        !blocker &&
                        column.cards.some((each) => near.waiting.has(each.item_id) || each.item_id === selected)}
                      aria-label={column.name}
                      ondragover={(event) => dragOverLane(event, column)}
                      ondragleave={(event) => dragLeave(event, column)}
                      ondrop={(event) => drop(event, value, column)}
                    >
                      <button
                        data-strip={laneKey(column)}
                        aria-expanded="false"
                        aria-label="Expand {column.name} · {column.cards.length}"
                        title="Expand {column.name}"
                        onclick={() => toggle(column)}
                      >
                        {@render chevron(true)}
                        <span>{column.name} · {column.cards.length}</span>
                      </button>
                    </section>
                  {:else}
                    <section
                      class="column"
                      class:readiness
                      class:target={dropTarget === column}
                      aria-label={column.name}
                      ondragover={(event) => dragOverLane(event, column)}
                      ondragleave={(event) => dragLeave(event, column)}
                      ondrop={(event) => drop(event, value, column)}
                    >
                      <header>
                        <button
                          class="fold"
                          data-fold={laneKey(column)}
                          aria-expanded="true"
                          aria-label="Collapse {column.name}"
                          title="Collapse {column.name}"
                          onclick={() => toggle(column)}
                        >
                          {@render chevron(false)}
                        </button>
                        <span class="name">{column.name}</span>
                        <span class="count">{column.cards.length}</span>
                      </header>
                      <div class="cards">
                        {#if readiness}
                          {#each sections(value, column) as section (section.name ?? '')}
                            {#if section.name !== null}
                              <h3 class="section" class:go={section.name === 'Can start'} class:hold={section.name === 'Waiting'}>
                                {section.name} · {section.cards.length}
                              </h3>
                            {/if}
                            {#each section.cards as card (card.item_id)}
                              {@render cardView(value, targets, card, kind, waits, near, selectedName)}
                            {/each}
                          {/each}
                        {:else}
                          {#each column.cards as card (card.item_id)}
                            {@render cardView(value, targets, card, kind, waits, near, selectedName)}
                          {/each}
                        {/if}
                      </div>
                    </section>
                  {/if}
                {/each}
              </div>
            </div>
          {/if}
        </div>
        {#if reading !== null && detail !== null}
          {@const itemId = reading.itemId}
          <CardReader card={reading} load={detail} onclose={closeCard}>
            {#snippet status(fallback: string)}
              {@render statusControl(value, itemId, fallback)}
            {/snippet}
            {#snippet banner()}
              {@render readerRefusal(itemId)}
            {/snippet}
          </CardReader>
        {/if}
      </div>
    {/snippet}
  </LoadView>
{/if}

<style>
  .project {
    position: relative;
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  .under {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  .toolbar {
    flex: none;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 12px;
    border-bottom: 1px solid var(--border);
  }
  .project-title {
    margin: 0;
    overflow: hidden;
    color: var(--text);
    font-size: 13px;
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .not-done {
    flex: none;
    color: var(--text-muted);
    font-size: 12px;
    white-space: nowrap;
  }
  .toggle {
    flex: none;
    margin-left: auto;
    padding: 2px 12px;
    border: 1px solid var(--border);
    border-radius: 5px;
    color: var(--text-muted);
  }
  .toggle:hover {
    background: var(--bg-hover);
  }
  .toggle[aria-pressed='true'] {
    background: var(--bg-selected);
    color: var(--text);
  }
  .toggle + .modes {
    margin-left: 0;
  }
  .board-row {
    flex: 1;
    display: flex;
    min-width: 0;
    min-height: 0;
  }
  .modes {
    display: inline-flex;
    flex: none;
    margin-left: auto;
    border: 1px solid var(--border);
    border-radius: 5px;
    overflow: hidden;
  }
  .modes button {
    padding: 2px 12px;
    border-right: 1px solid var(--border);
    color: var(--text-muted);
  }
  .modes button:last-child {
    border-right: 0;
  }
  .modes button:hover {
    background: var(--bg-hover);
  }
  .modes button.on {
    background: var(--bg-selected);
    color: var(--text);
  }
  .failure {
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 10px 10px 0;
    padding: 8px 10px;
    border: 1px solid var(--danger);
    border-radius: 6px;
  }
  .failure .lines {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .failure p {
    margin: 0;
    color: var(--danger);
  }
  .failure button {
    border: 1px solid var(--border);
    border-radius: 4px;
    padding: 2px 10px;
    color: var(--text);
    background: var(--bg);
  }
  /* The reader's banner, between its header and its scrolling content, so it never scrolls away. */
  .failure.pinned {
    flex: none;
    margin: 10px 12px 0;
  }
  .board {
    flex: 1;
    display: flex;
    gap: 10px;
    padding: 10px;
    overflow: auto;
    min-width: 0;
    min-height: 0;
  }
  .column {
    width: 260px;
    flex: none;
    display: flex;
    flex-direction: column;
    min-height: 0;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--bg-chrome);
  }
  .column.target {
    border-color: var(--accent);
    background: var(--bg-selected);
  }
  header {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 10px;
    font-weight: 600;
  }
  .count {
    margin-left: auto;
    padding: 0 6px;
    border-radius: 8px;
    color: var(--text-muted);
    background: var(--bg-hover);
    font-size: 12px;
  }
  .cards {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 0 8px 8px;
    overflow-y: auto;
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
  /* Room for a card's ring and the tag on its top edge. */
  .column.readiness .cards {
    gap: 10px;
    padding-top: 8px;
  }
  .card.readiness .number {
    order: -1;
  }
  .card.start {
    border-left: 3px solid var(--ok);
  }
  /* A held card fades as a whole, as the mockup on #79 shows, below 4.5:1 on purpose. The
     background and border fade by mixing with transparent, and the contents by opacity, so the
     ring and its tag on the card itself stay at full strength. Move to is a control and does not
     fade. */
  .card.held {
    --fade: 62%;
    background: color-mix(in srgb, var(--bg) var(--fade), transparent);
  }
  .card.held:not(:hover, :focus-within) {
    border-color: color-mix(in srgb, var(--border) var(--fade), transparent);
  }
  .card.held > .open,
  .card.held > .links,
  .card.held .part > .open,
  .card.held .part > .labels {
    opacity: var(--fade);
  }
  .card.selected {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
  .card.blocker {
    outline: 2px solid var(--warn);
    outline-offset: 1px;
  }
  .card.waiting {
    outline: 2px dashed var(--accent);
    outline-offset: 1px;
  }
  .tag {
    position: absolute;
    top: -9px;
    right: 8px;
    padding: 0 4px;
    border-radius: 3px;
    background: var(--bg);
    font-size: 11px;
    line-height: 16px;
  }
  .card.blocker .tag {
    color: var(--warn);
  }
  .card.waiting .tag {
    color: var(--accent);
  }
  .section {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 4px 2px 0;
    color: var(--text-muted);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.04em;
    text-transform: uppercase;
  }
  .section::after {
    content: '';
    flex: 1;
    border-top: 1px solid var(--border);
  }
  .section.go {
    color: var(--ok);
  }
  .section.hold {
    color: var(--warn);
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
  .strip {
    width: 36px;
  }
  .strip.blocker {
    outline: 2px solid var(--warn);
    outline-offset: 1px;
  }
  .strip.waiting {
    outline: 2px dashed var(--accent);
    outline-offset: 1px;
  }
  /* The chevron sits above the sideways name; the name alone turns, so the chevron points right. */
  .strip button {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    padding: 10px 0;
    color: var(--text-muted);
    font-weight: 600;
  }
  .strip button span {
    writing-mode: vertical-rl;
  }
  .strip button:hover {
    color: var(--text);
    background: var(--bg-hover);
  }
  .fold {
    display: inline-flex;
    flex: none;
    align-items: center;
    justify-content: center;
    width: 20px;
    height: 20px;
    margin: -2px 0 -2px -4px;
    padding: 0;
    border-radius: 4px;
    color: var(--text-muted);
  }
  .fold:hover {
    color: var(--text);
    background: var(--bg-hover);
  }
  .links {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 3px;
    margin: 0;
    padding: 0 8px 8px;
    list-style: none;
    color: var(--text-muted);
    font-size: 12px;
  }
  .links li {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .card.dragging,
  .card[aria-busy='true'] {
    opacity: 0.6;
  }
  .card[draggable='true'] {
    cursor: grab;
  }
  .open {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 8px;
    border: none;
    background: none;
    text-align: left;
    cursor: inherit;
  }
  .number {
    color: var(--text-muted);
    font-size: 12px;
  }
  .labels {
    display: flex;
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
  .move {
    padding: 0 8px 8px;
  }
  /* A side-by-side card: the title column takes the larger share, and each column keeps the
     order cardColumns gives it, which is also the keyboard order. */
  .sides {
    display: flex;
    min-width: 0;
  }
  .part {
    flex: 2 1 0;
    min-width: 0;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 6px;
    padding: 8px;
  }
  .part.main {
    flex: 3 1 0;
    align-items: stretch;
    padding: 0;
  }
  .part .move {
    padding: 0;
  }
  .part .open {
    overflow-wrap: anywhere;
  }
  .move-button {
    border: 1px solid var(--border);
    border-radius: 4px;
    padding: 1px 8px;
    color: var(--text-muted);
    background: var(--bg);
    font-size: 12px;
  }
  .move-button:hover:not([aria-disabled='true']) {
    color: var(--text);
    background: var(--bg-hover);
  }
  .menu {
    position: absolute;
    z-index: 1;
    left: 8px;
    right: 8px;
    display: flex;
    flex-direction: column;
    padding: 4px;
    border: 1px solid var(--border);
    border-radius: 5px;
    background: var(--bg);
  }
  /* The reader's Status looks like the plain value until hovered or focused. */
  .status {
    position: relative;
  }
  .status-button {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    margin: -2px -6px;
    padding: 1px 6px;
    border: 1px solid transparent;
    border-radius: 4px;
    color: var(--text);
    background: transparent;
  }
  .status-button:hover:not([aria-disabled='true']),
  .status-button:focus-visible {
    border-color: var(--border);
    background: var(--bg-hover);
  }
  .moving {
    color: var(--text-muted);
    font-size: 12px;
  }
  .status .menu {
    left: -6px;
    right: auto;
    top: calc(100% + 4px);
    min-width: max-content;
  }
  .chip {
    padding: 0 6px;
    border: 1px solid transparent;
    border-radius: 8px;
    font-size: 11px;
    white-space: nowrap;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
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
  /* A Graph card's lane name when it is a button. */
  .lane-control {
    position: relative;
    display: flex;
    min-width: 0;
  }
  button.chip {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  button.chip:hover:not([aria-disabled='true']),
  button.chip[aria-expanded='true'] {
    border-color: currentColor;
  }
  .chip svg,
  .lane-moving {
    flex: none;
  }
  .lane-name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  /* Opens leftward from the card's right side and never wider than the card, because the graph
     cannot scroll to what passes its left edge. */
  .lane-control .menu {
    top: calc(100% + 4px);
    left: auto;
    right: 0;
    width: max-content;
    max-width: 240px;
    overflow-wrap: anywhere;
  }
  .menu button {
    padding: 4px 8px;
    border: none;
    border-radius: 3px;
    color: var(--text);
    background: none;
    text-align: left;
  }
  .menu button:hover,
  .menu button:focus {
    background: var(--bg-hover);
  }
</style>
