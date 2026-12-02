// The Graph view's layout, worked out from the board the interface already holds. Plain TypeScript
// so `npm test` runs it. Every readiness answer comes from board.ts, so the Graph cannot disagree
// with the Readiness view or the Up next panel. The layout reads the blocked-by links between cards
// among the cards it is given alone, never a lane or an issue state, so with Done cards shown a move
// or a closed blocker changes no card's place. With them hidden, `analyze` leaves out every card in
// a lane named Done, while readiness is still read from the whole board.
import { blockersLeft, couldBeReady, laneKind, upNext } from './board.ts';
import type { Board, Card, IssueLink } from './types';

/** A blocked-by link whose blocker is another card on the board: `from` blocks `to`. */
type Link = { from: string; to: string; link: IssueLink; card: Card };

/** The cards the Graph shows, every card or every card outside a Done lane, and the links between
 *  them, one per pair, in board order of the waiting card, and the
 *  strongly connected component of every card that has one. A component of more than one card is a
 *  cycle. A link from a card to itself is ignored. */
type Links = { cards: Card[]; links: Link[]; component: Map<string, number>; members: Map<number, Card[]> };

function analyze(board: Board, showDone: boolean): Links {
  const cards = board.columns.filter((column) => showDone || laneKind(column) !== 'done').flatMap((column) => column.cards);
  const shown = new Set(cards.map((card) => card.item_id));
  const links: Link[] = [];
  const seen = new Set<string>();
  for (const card of cards) {
    for (const link of card.blocked_by) {
      const from = link.item_id;
      if (from === null || from === card.item_id || !shown.has(from)) continue;
      const pair = `${from}>${card.item_id}`;
      if (seen.has(pair)) continue;
      seen.add(pair);
      links.push({ from, to: card.item_id, link, card });
    }
  }
  const out = new Map<string, string[]>();
  for (const { from, to } of links) out.set(from, [...(out.get(from) ?? []), to]);

  // Tarjan's algorithm with an explicit stack, so a long chain or a cycle cannot overflow or loop.
  const component = new Map<string, number>();
  const index = new Map<string, number>();
  const low = new Map<string, number>();
  const onStack = new Set<string>();
  const stack: string[] = [];
  let next = 0;
  let count = 0;
  for (const root of cards) {
    if (index.has(root.item_id)) continue;
    const work: { id: string; edge: number }[] = [{ id: root.item_id, edge: 0 }];
    index.set(root.item_id, next);
    low.set(root.item_id, next++);
    stack.push(root.item_id);
    onStack.add(root.item_id);
    while (work.length > 0) {
      const frame = work[work.length - 1];
      const targets = out.get(frame.id) ?? [];
      if (frame.edge < targets.length) {
        const target = targets[frame.edge++];
        if (!index.has(target)) {
          index.set(target, next);
          low.set(target, next++);
          stack.push(target);
          onStack.add(target);
          work.push({ id: target, edge: 0 });
        } else if (onStack.has(target)) {
          low.set(frame.id, Math.min(low.get(frame.id)!, index.get(target)!));
        }
        continue;
      }
      work.pop();
      if (work.length > 0) {
        const parent = work[work.length - 1].id;
        low.set(parent, Math.min(low.get(parent)!, low.get(frame.id)!));
      }
      if (low.get(frame.id) === index.get(frame.id)) {
        let member: string;
        do {
          member = stack.pop()!;
          onStack.delete(member);
          component.set(member, count);
        } while (member !== frame.id);
        count++;
      }
    }
  }
  const members = new Map<number, Card[]>();
  for (const card of cards) {
    const id = component.get(card.item_id)!;
    members.set(id, [...(members.get(id) ?? []), card]);
  }
  return { cards, links, component, members };
}

/** A card the Graph draws, at its column and row of the grid. */
export type Placed = { card: Card; column: number; row: number };

/** The Graph's layout: the cards with a blocked-by link, placed, and every other card, in board
 *  order. Every card shown is in exactly one of the two; a hidden Done card is in neither. */
export type GraphLayout = { placed: Placed[]; loose: Card[] };

/** Places every card shown that has a blocked-by link, or that another card shown names as a
 *  blocker. A card's column is one more than the largest column among the shown cards that block
 *  it, and 0 when none does; a cycle's cards share one column. Rows are given from the
 *  last column back, each card at the free row nearest the mean row of the cards it blocks, so a
 *  chain sits on one row. */
export function graphLayout(board: Board, showDone: boolean): GraphLayout {
  const { cards, links, component, members } = analyze(board, showDone);
  const blocker = new Set(links.map((each) => each.from));
  const isPlaced = (card: Card) => card.blocked_by.length > 0 || blocker.has(card.item_id);
  const order = new Map(cards.map((card, at) => [card.item_id, at]));

  // The column of each component, by Kahn's algorithm over the components the links join.
  const into = new Map<number, Set<number>>();
  const from = new Map<number, Set<number>>();
  for (const each of links) {
    const a = component.get(each.from)!;
    const b = component.get(each.to)!;
    if (a === b) continue;
    if (!from.has(a)) from.set(a, new Set());
    if (!into.has(b)) into.set(b, new Set());
    from.get(a)!.add(b);
    into.get(b)!.add(a);
  }
  const columnOf = new Map<number, number>();
  const waiting = new Map<number, number>();
  const ready: number[] = [];
  for (const id of members.keys()) {
    waiting.set(id, into.get(id)?.size ?? 0);
    if (waiting.get(id) === 0) {
      columnOf.set(id, 0);
      ready.push(id);
    }
  }
  while (ready.length > 0) {
    const id = ready.shift()!;
    for (const target of from.get(id) ?? []) {
      columnOf.set(target, Math.max(columnOf.get(target) ?? 0, columnOf.get(id)! + 1));
      const left = waiting.get(target)! - 1;
      waiting.set(target, left);
      if (left === 0) ready.push(target);
    }
  }

  const placed = cards.filter(isPlaced).map((card) => ({ card, column: columnOf.get(component.get(card.item_id)!)!, row: -1 }));
  const blocks = new Map<string, string[]>();
  for (const each of links) blocks.set(each.from, [...(blocks.get(each.from) ?? []), each.to]);
  const rowOf = new Map<string, number>();
  const width = placed.reduce((most, each) => Math.max(most, each.column + 1), 0);
  for (let column = width - 1; column >= 0; column--) {
    const here = placed.filter((each) => each.column === column);
    const mean = new Map<string, number | null>();
    for (const each of here) {
      const rows = (blocks.get(each.card.item_id) ?? []).flatMap((id) => (rowOf.has(id) ? [rowOf.get(id)!] : []));
      mean.set(each.card.item_id, rows.length === 0 ? null : rows.reduce((sum, row) => sum + row, 0) / rows.length);
    }
    // Cards that block nothing placed go last; ties keep board order.
    const key = (each: Placed) => mean.get(each.card.item_id) ?? Infinity;
    here.sort((a, b) => (key(a) === key(b) ? 0 : key(a) - key(b)) || order.get(a.card.item_id)! - order.get(b.card.item_id)!);
    const used = new Set<number>();
    for (const each of here) {
      const want = mean.get(each.card.item_id) ?? 0;
      each.row = nearestFree(used, want);
      used.add(each.row);
      rowOf.set(each.card.item_id, each.row);
    }
  }
  return { placed, loose: cards.filter((card) => !isPlaced(card)) };
}

/** The free row nearest `want`, the lower one on a tie. */
function nearestFree(used: ReadonlySet<number>, want: number): number {
  let best = -1;
  // A free row exists at or below used.size, and none past want + used.size + 1 can be nearer.
  for (let row = 0; row <= Math.ceil(want) + used.size + 1; row++) {
    if (!used.has(row) && (best === -1 || Math.abs(row - want) < Math.abs(best - want))) best = row;
  }
  return best;
}

/** An arrow from the blocker's card to the card it blocks. `cleared` when the blocker no longer
 *  makes the card wait, as `blockersLeft` decides; `cycle` when both cards are in one cycle. */
export type GraphEdge = { from: string; to: string; cleared: boolean; cycle: boolean };

/** One edge per blocked-by link between two cards shown, in board order. `cleared` reads the whole
 *  board, hidden Done cards included. */
export function graphEdges(board: Board, showDone: boolean): GraphEdge[] {
  const { links, component } = analyze(board, showDone);
  const left = new Map<string, IssueLink[]>();
  return links.map(({ from, to, link, card }) => {
    if (!left.has(to)) left.set(to, blockersLeft(board, card));
    return { from, to, cleared: !left.get(to)!.includes(link), cycle: component.get(from) === component.get(to) };
  });
}

/** For each card shown in a cycle of shown cards, the other cards of that cycle, in board order. */
export function graphCycles(board: Board, showDone: boolean): Map<string, Card[]> {
  const { members } = analyze(board, showDone);
  const cycles = new Map<string, Card[]>();
  for (const group of members.values()) {
    if (group.length < 2) continue;
    for (const card of group) cycles.set(card.item_id, group.filter((each) => each !== card));
  }
  return cycles;
}

/** The number of cards in every lane named Done, which the Graph hides until asked. */
export function doneCount(board: Board): number {
  return board.columns.filter((column) => laneKind(column) === 'done').reduce((sum, column) => sum + column.cards.length, 0);
}

/** A card the Graph marks: one that can start now, from Ready's Can start section, or a Backlog card
 *  nothing blocks, free to make Ready. */
export type GraphMark = { kind: 'start'; high: boolean } | { kind: 'free' };

/** The marked cards by item ID. Taken from `upNext` and `couldBeReady`, so the Graph marks exactly
 *  the cards the Up next panel lists. */
export function graphMarks(board: Board): Map<string, GraphMark> {
  const marks = new Map<string, GraphMark>();
  for (const pick of upNext(board)) marks.set(pick.card.item_id, { kind: 'start', high: pick.high });
  for (const card of couldBeReady(board)) marks.set(card.item_id, { kind: 'free' });
  return marks;
}

/** A card's box, relative to the Graph's grid. */
export type Rect = { x: number; y: number; width: number; height: number };

const round = (value: number) => Math.round(value * 10) / 10;

/** An SVG path from the blocker's box to the waiting card's box. Boxes side by side: it leaves the
 *  blocker by the edge facing the waiting card and ends on the waiting card's facing edge. Boxes in
 *  one column, as in a cycle: it leaves and enters by the right edge when it runs down and by the
 *  left edge when it runs up, bowing into the gap beside the column, so the two arrows of a two-card
 *  cycle neither lie on each other nor pass behind a card. */
export function arrowPath(from: Rect, to: Rect): string {
  const fromRight = from.x + from.width;
  const toRight = to.x + to.width;
  const fromMid = from.y + from.height / 2;
  const toMid = to.y + to.height / 2;
  const point = (x: number, y: number) => `${round(x)} ${round(y)}`;
  if (to.x >= fromRight || toRight <= from.x) {
    const [sx, ex] = to.x >= fromRight ? [fromRight, to.x] : [from.x, toRight];
    const sign = Math.sign(ex - sx) || 1;
    const bend = Math.max(24, Math.abs(ex - sx) / 2);
    return `M ${point(sx, fromMid)} C ${point(sx + sign * bend, fromMid)}, ${point(ex - sign * bend, toMid)}, ${point(ex, toMid)}`;
  }
  const down = toMid >= fromMid;
  const sx = down ? fromRight : from.x;
  const ex = down ? toRight : to.x;
  const out = down ? 1 : -1;
  const bow = Math.max(20, Math.min(40, Math.abs(toMid - fromMid) / 4));
  return `M ${point(sx, fromMid)} C ${point(sx + out * bow, fromMid)}, ${point(ex + out * bow, toMid)}, ${point(ex, toMid)}`;
}
