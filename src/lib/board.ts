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

/** Whether a lane shows as a strip. In Readiness a Done lane starts folded and every other lane
 *  open; in Lanes every lane starts open. A lane whose key is in `flipped`, the lanes the user has
 *  toggled in this mode, is the opposite of how it starts. */
export function isFolded(readiness: boolean, column: Column, flipped: ReadonlySet<string>): boolean {
  const startsFolded = readiness && laneKind(column) === 'done';
  return startsFolded !== flipped.has(laneKey(column));
}

/** The lane the card with `itemId` is in, or undefined when it is not on the board. */
export function laneOf(board: Board, itemId: string): Column | undefined {
  return board.columns.find((column) => column.cards.some((card) => card.item_id === itemId));
}

/** A blocker is cleared when its issue is closed or its card is in a Done lane. Its lane is read
 *  from the board on screen, so a card moved in the app changes the cards that wait on it at once. */
function cleared(board: Board, link: IssueLink): boolean {
  if (link.state === 'closed') return true;
  const lane = link.item_id === null ? undefined : laneOf(board, link.item_id);
  return lane !== undefined && laneKind(lane) === 'done';
}

/** The blockers that still make `card` wait. Only blocked-by links count, never the parent. A card
 *  in a Done lane waits on nothing, so no blocker counts it among the cards it unblocks. */
export function blockersLeft(board: Board, card: Card): IssueLink[] {
  const lane = laneOf(board, card.item_id);
  if (lane !== undefined && laneKind(lane) === 'done') return [];
  return card.blocked_by.filter((link) => !cleared(board, link));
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

/** The cards of Backlog's Unblocked section: nothing left blocks them, so they could be made Ready. */
export function couldBeReady(board: Board): Card[] {
  return sectionCards(board, 'backlog', 'Unblocked');
}
