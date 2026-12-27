// Card placement on a board the interface already holds. Plain TypeScript so `npm test` runs it.
import type { Board, Card, Column, IssueLink } from './types';

/** Moves a card to the lane with `optionId`, at `index` or at the end. Does nothing and returns
 *  false when the card or the lane is not on the board. */
export function placeCard(board: Board, itemId: string, optionId: string | null, index?: number): boolean {
  const from = board.columns.find((column) => column.cards.some((card) => card.item_id === itemId));
  const to = board.columns.find((column) => column.option_id === optionId);
  if (from === undefined || to === undefined) return false;
  const [card] = from.cards.splice(
    from.cards.findIndex((each) => each.item_id === itemId),
    1,
  );
  to.cards.splice(Math.min(index ?? to.cards.length, to.cards.length), 0, card);
  return true;
}

/** A board fetched while moves were waiting for GitHub may still show those cards in their old
 *  lanes. Puts each one in the lane it is moving to, so a refresh never undoes a move on screen. */
export function withPendingMoves(board: Board, pending: Readonly<Record<string, string>>): Board {
  for (const [itemId, optionId] of Object.entries(pending)) {
    const lane = board.columns.find((column) => column.cards.some((card) => card.item_id === itemId));
    if (lane?.option_id !== optionId) placeCard(board, itemId, optionId);
  }
  return board;
}

/** The lanes a card in `column` can move to: every other lane that is a Status option. Never the
 *  app's own lane of items with no status, since no move clears a card's Status. */
export function moveTargets(board: Board, column: Column): Column[] {
  return board.columns.filter((target) => target !== column && target.option_id !== null);
}

/** Whether the lane takes the card being dragged over it. A browser offers a drop only when the
 *  dragover event is canceled, so the app's own lane of items with no status never cancels it. */
export function dragOver(event: DragEvent, dragging: string | null, column: Column): boolean {
  if (dragging === null || column.option_id === null) return false;
  event.preventDefault();
  if (event.dataTransfer) event.dataTransfer.dropEffect = 'move';
  return true;
}

/** What a lane means to the Readiness view, by its name, trimmed and in any case. The app's own
 *  lane of items with no status is none of them. */
export type LaneKind = 'backlog' | 'ready' | 'done';

const LANE_KINDS: readonly LaneKind[] = ['backlog', 'ready', 'done'];

export function laneKind(column: Column): LaneKind | null {
  if (column.option_id === null) return null;
  const name = column.name.trim().toLowerCase();
  return LANE_KINDS.find((kind) => kind === name) ?? null;
}

/** The key a lane's fold state is kept under: its Status option ID, so two lanes with one name fold
 *  apart, or '' for the app's own lane of items with no status. */
export function laneKey(column: Column): string {
  return column.option_id ?? '';
}

/** A Project view mode that folds lanes. The Graph folds none. */
export type FoldMode = 'lanes' | 'readiness';

/** For each mode, the names of the lanes that start folded, from the Settings page. */
export type FoldTemplate = { readonly lanes: readonly string[]; readonly readiness: readonly string[] };

/** A project's folds for the session: the template as it was when the board was first shown, and
 *  for each mode the lanes the user has toggled since, by lane key. */
export type Folds = { readonly starts: FoldTemplate; readonly flipped: { readonly [mode in FoldMode]: ReadonlySet<string> } };

/** The template used when the settings cannot be read, and the one core saves by default: Readiness
 *  folds Done, Lanes folds nothing. */
export const BUILT_IN_TEMPLATE: FoldTemplate = { lanes: [], readiness: ['Done'] };

const sameName = (a: string, b: string): boolean => a.trim().toLowerCase() === b.trim().toLowerCase();

/** Whether a lane starts folded under `names`: its name on screen, trimmed and in any case, is one
 *  of them. The app's own lane of items with no status matches by the name it shows too. */
export function startsFolded(names: readonly string[], column: Column): boolean {
  return names.some((name) => sameName(name, column.name));
}

/** Whether a lane shows as a strip: as the kept template starts it, or the opposite when the user
 *  has toggled it in this mode. With no entry, as the built-in template starts it. */
export function isFolded(folds: Folds | undefined, mode: FoldMode, column: Column): boolean {
  const starts = folds?.starts ?? BUILT_IN_TEMPLATE;
  return startsFolded(starts[mode], column) !== (folds?.flipped[mode].has(laneKey(column)) ?? false);
}

/** Keeps `template` for the project the first time its board is shown. An entry is never replaced,
 *  so the session's folds rule, and a later template change reaches only boards first shown after
 *  it. */
export function seedFolds(store: Map<string, Folds>, projectKey: string, template: FoldTemplate): void {
  if (store.has(projectKey)) return;
  store.set(projectKey, {
    starts: { lanes: [...template.lanes], readiness: [...template.readiness] },
    flipped: { lanes: new Set(), readiness: new Set() },
  });
}

/** Drops the refusal of the card with `itemId` from the project's lines and keeps every other card's
 *  and every other project's. Stores a new list, so a reactive map sees the change, and removes the
 *  project's entry when no line is left. */
export function dismissRefusal<T extends { itemId: string }>(store: Map<string, T[]>, projectKey: string, itemId: string): void {
  const lines = store.get(projectKey);
  if (lines === undefined || !lines.some((each) => each.itemId === itemId)) return;
  const kept = lines.filter((each) => each.itemId !== itemId);
  if (kept.length === 0) store.delete(projectKey);
  else store.set(projectKey, kept);
}

/** Folds or opens a lane in one mode, storing a new entry so a reactive map sees the change. */
export function toggleFold(store: Map<string, Folds>, projectKey: string, mode: FoldMode, key: string): void {
  const folds = store.get(projectKey) ?? {
    starts: BUILT_IN_TEMPLATE,
    flipped: { lanes: new Set<string>(), readiness: new Set<string>() },
  };
  const set = new Set(folds.flipped[mode]);
  if (set.has(key)) set.delete(key);
  else set.add(key);
  store.set(projectKey, { ...folds, flipped: { ...folds.flipped, [mode]: set } });
}

/** The Project view's modes, as its Lanes, Readiness and Graph buttons pick them. */
export type BoardMode = 'lanes' | 'readiness' | 'graph';

/** What the Project view shows of one project: the mode, whether Readiness shows the Up next panel,
 *  whether the Graph draws the cards in lanes named Done, and whether it leaves out the cards with
 *  no blocked-by or child link to another card shown. */
export type ViewState = {
  readonly mode: BoardMode;
  readonly upNextShown: boolean;
  readonly doneShown: boolean;
  readonly unlinkedHidden: boolean;
};

/** How a project first shown in a session starts. */
export const INITIAL_VIEW: ViewState = { mode: 'lanes', upNextShown: true, doneShown: false, unlinkedHidden: false };

/** The project's view state, or the starting one when nothing has changed it or there is no project. */
export function viewState(store: Map<string, ViewState>, projectKey: string | null): ViewState {
  return (projectKey === null ? undefined : store.get(projectKey)) ?? INITIAL_VIEW;
}

/** Changes the values in `change` and keeps the project's others, storing a new entry so a reactive
 *  map sees the change. */
export function setViewState(store: Map<string, ViewState>, projectKey: string, change: Partial<ViewState>): void {
  store.set(projectKey, { ...viewState(store, projectKey), ...change });
}

/** The lane the card with `itemId` is in, or undefined when it is not on the board. */
export function laneOf(board: Board, itemId: string): Column | undefined {
  return board.columns.find((column) => column.cards.some((card) => card.item_id === itemId));
}

/** The accessible name of a button that shows a card's lane and opens its menu of lanes. */
export function statusLabel(name: string, moving: boolean): string {
  return moving ? `Status: ${name}, moving` : `Status: ${name}`;
}

/** The cards on the board whose lane is not Done, as `laneKind` decides it, so the count and the
 *  Readiness view agree on which lane is Done. The app's own lane of items with no status counts. */
export function notDone(board: Board): number {
  return board.columns.reduce((sum, column) => (laneKind(column) === 'done' ? sum : sum + column.cards.length), 0);
}

/** A blocker or a child is cleared when its issue is closed or its card is in a Done lane. Its
 *  lane is read from the board on screen, so a card moved in the app changes the cards that wait on
 *  it at once. */
function cleared(board: Board, link: IssueLink): boolean {
  if (link.state === 'closed') return true;
  const lane = link.item_id === null ? undefined : laneOf(board, link.item_id);
  return lane !== undefined && laneKind(lane) === 'done';
}

/** Whether two links are to one issue. Matched by repository and number, since an issue that is not
 *  on the board has no `item_id`. */
export function sameIssue(a: IssueLink, b: IssueLink): boolean {
  return a.repository === b.repository && a.number === b.number;
}

/** The links in `links` that still make `card` wait, each issue once. A card in a Done lane waits
 *  on nothing, so no blocker or child counts it among the cards it unblocks. */
function linksLeft(board: Board, card: Card, links: IssueLink[]): IssueLink[] {
  const lane = laneOf(board, card.item_id);
  if (lane !== undefined && laneKind(lane) === 'done') return [];
  return links.filter((link, at) => !cleared(board, link) && links.findIndex((each) => sameIssue(each, link)) === at);
}

/** The child cards that still make `card` wait. */
export function childrenLeft(board: Board, card: Card): IssueLink[] {
  return linksLeft(board, card, card.children);
}

/** Everything that still makes `card` wait: its blocked-by links, then its children, never its
 *  parent. An issue that is both comes back once, as a child. */
export function blockersLeft(board: Board, card: Card): IssueLink[] {
  const children = childrenLeft(board, card);
  const blockers = linksLeft(board, card, card.blocked_by).filter((link) => !children.some((child) => sameIssue(child, link)));
  return [...blockers, ...children];
}

/** For each card on the board, the cards that wait on it, in board order. */
export function waitingOn(board: Board): Map<string, Card[]> {
  const waiting = new Map<string, Card[]>();
  for (const card of board.columns.flatMap((column) => column.cards)) {
    for (const link of blockersLeft(board, card)) {
      if (link.item_id === null || waiting.get(link.item_id)?.includes(card)) continue;
      waiting.set(link.item_id, [...(waiting.get(link.item_id) ?? []), card]);
    }
  }
  return waiting;
}

/** The cards on the board that `card` still blocks. */
export function unblocks(board: Board, card: Card): Card[] {
  return waitingOn(board).get(card.item_id) ?? [];
}

/** The cards the card with `itemId` waits on, and the cards waiting on it, by item ID. A card in
 *  both groups, as in a cycle, is a blocker only. */
export type Related = { blockers: Set<string>; waiting: Set<string> };

export function related(board: Board, itemId: string | null): Related {
  const card = itemId === null ? undefined : laneOf(board, itemId)?.cards.find((each) => each.item_id === itemId);
  if (card === undefined) return { blockers: new Set(), waiting: new Set() };
  const blockers = new Set(blockersLeft(board, card).flatMap((link) => (link.item_id === null ? [] : [link.item_id])));
  const waiting = new Set(unblocks(board, card).flatMap((each) => (blockers.has(each.item_id) ? [] : [each.item_id])));
  return { blockers, waiting };
}

/** A part of a lane in the Readiness view. `name` is null when the lane is not split. */
export type Section = { name: string | null; cards: Card[] };

/** A Ready lane splits into Can start and Waiting, a Backlog lane into Unblocked and Blocked, both
 *  always shown; any other lane is one unnamed section. Cards keep board order. */
export function sections(board: Board, column: Column): Section[] {
  const kind = laneKind(column);
  if (kind !== 'ready' && kind !== 'backlog') return [{ name: null, cards: column.cards }];
  const free = column.cards.filter((card) => blockersLeft(board, card).length === 0);
  const held = column.cards.filter((card) => !free.includes(card));
  return kind === 'ready'
    ? [
        { name: 'Can start', cards: free },
        { name: 'Waiting', cards: held },
      ]
    : [
        { name: 'Unblocked', cards: free },
        { name: 'Blocked', cards: held },
      ];
}

/** A card the Up next panel offers: whether it has the `high` label, and the cards on the board
 *  it still blocks, in board order. */
export type Pick = { card: Card; high: boolean; unblocks: Card[] };

/** The cards in the section named `name` of every lane of kind `kind`, in board order. Taken from
 *  `sections`, so the panel and the lanes cannot disagree about which cards are free. */
function sectionCards(board: Board, kind: LaneKind, name: string): Card[] {
  return board.columns
    .filter((column) => laneKind(column) === kind)
    .flatMap((column) => sections(board, column).find((section) => section.name === name)?.cards ?? []);
}

/** The cards of Ready's Can start section, ranked: `high` label first, then most cards unblocked.
 *  The sort is stable, so a tie keeps Ready's order. */
export function upNext(board: Board): Pick[] {
  const waits = waitingOn(board);
  return sectionCards(board, 'ready', 'Can start')
    .map((card) => ({
      card,
      high: card.labels.some((label) => label.trim().toLowerCase() === 'high'),
      unblocks: waits.get(card.item_id) ?? [],
    }))
    .sort((a, b) => Number(b.high) - Number(a.high) || b.unblocks.length - a.unblocks.length);
}

/** The one reason a pick is where it is, the first that applies in ranking order. */
export function pickReason(pick: Pick): string {
  if (pick.high) return 'high';
  const count = pick.unblocks.length;
  if (count === 0) return 'Top of Ready';
  const names = pick.unblocks.map((each) => (each.number === null ? each.title : `#${each.number}`));
  return `Unblocks ${count} ${count === 1 ? 'card' : 'cards'}: ${names.join(', ')}`;
}

/** The cards of Backlog's Unblocked section: they have no blocker or child left to wait on, so they
 *  could be made Ready. */
export function couldBeReady(board: Board): Card[] {
  return sectionCards(board, 'backlog', 'Unblocked');
}
