// The Graph view's layout, worked out from the board the interface already holds. Plain TypeScript
// so `npm test` runs it. Every readiness answer comes from board.ts, so the Graph cannot disagree
// with the Readiness view or the Up next panel. A card's column comes from the blocked-by and child
// links between the cards shown alone, so with Done cards shown a move, or a closed blocker or
// child, changes no card's column. Its row comes from its lane and its place in the lane, so a move
// can change it. With Done cards hidden, `analyze` leaves out every card in a lane named Done,
// while readiness is still read from the whole board.
import { blockersLeft, couldBeReady, laneKind, upNext } from './board.ts';
import type { Board, Card, IssueLink } from './types';

/** A blocked-by or child link between two cards shown: `card`, whose ID is `to`, waits on its
 *  blocker or child `from`. */
type Link = { from: string; to: string; card: Card };

/** The cards the Graph shows, every card or every card outside a Done lane, and the links between
 *  them, one per pair even when a card is both child and blocker, in board order of the waiting
 *  card, and the strongly connected component of every card that has one. A component of more than
 *  one card is a cycle. A link from a card to itself is ignored. */
type Links = { cards: Card[]; links: Link[]; component: Map<string, number>; members: Map<number, Card[]> };

function analyze(board: Board, showDone: boolean): Links {
  const cards = board.columns.filter((column) => showDone || laneKind(column) !== 'done').flatMap((column) => column.cards);
  const shown = new Set(cards.map((card) => card.item_id));
  const links: Link[] = [];
  const seen = new Set<string>();
  for (const card of cards) {
    for (const link of [...card.blocked_by, ...card.children]) {
      const from = link.item_id;
      if (from === null || from === card.item_id || !shown.has(from)) continue;
      const pair = `${from}>${card.item_id}`;
      if (seen.has(pair)) continue;
      seen.add(pair);
      links.push({ from, to: card.item_id, card });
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

/** The Graph's layout: every card shown, placed, sorted by row and then column, so the DOM and Tab
 *  order follow the grid. A hidden Done card, and with `hideUnlinked` an unlinked card, is not in it. */
export type GraphLayout = { placed: Placed[] };

/** Places every card shown. A card's column is one more than the largest column among the shown
 *  cards it waits on, its blockers and children, and 0 when there are none; a cycle's cards share
 *  one column. Rows go by a key: the app's own lane first, then the other lanes right to left, then
 *  lanes named Done, and the card's place in its lane. Each column-0 card, or cycle, starts a band
 *  of rows, taken in key order. From each, the cards waiting on it are visited in key order, depth
 *  first, and each goes in the band of the first card that reaches it. A band is as tall as the
 *  bands it holds put together, and at least its own card count; the bands it holds stack from its
 *  top in key order, and its own cards sit in its middle, the upper row on a tie. With
 *  `hideUnlinked`, the cards with no link to another card shown are left out. */
export function graphLayout(board: Board, showDone: boolean, hideUnlinked: boolean): GraphLayout {
  const { links, component, members } = analyze(board, showDone);

  // The sort key of each card shown.
  const lanes = board.columns.filter((column) => showDone || laneKind(column) !== 'done');
  const ordered = [
    ...lanes.filter((column) => column.option_id === null),
    ...lanes.filter((column) => column.option_id !== null && laneKind(column) !== 'done').reverse(),
    ...lanes.filter((column) => laneKind(column) === 'done'),
  ];
  const key = new Map<string, number>();
  for (const card of ordered.flatMap((column) => column.cards)) key.set(card.item_id, key.size);

  // Each component is one unit: its cards in key order, keyed by its smallest card key.
  const cardsOf = new Map<number, Card[]>();
  for (const [id, group] of members) cardsOf.set(id, group.toSorted((a, b) => key.get(a.item_id)! - key.get(b.item_id)!));
  const unitKey = (id: number) => key.get(cardsOf.get(id)![0].item_id)!;
  const byKey = (a: number, b: number) => unitKey(a) - unitKey(b);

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

  // Each unit holds the units it reaches first, depth first in key order. An explicit stack, so a
  // long chain cannot overflow. `finished` lists every unit after the units it holds.
  const linked = new Set(links.flatMap((each) => [component.get(each.from)!, component.get(each.to)!]));
  const roots = [...members.keys()].filter((id) => columnOf.get(id) === 0 && (!hideUnlinked || linked.has(id))).sort(byKey);
  const holds = new Map<number, number[]>();
  const claimed = new Set<number>(roots);
  const finished: number[] = [];
  for (const root of roots) {
    const work = [{ id: root, next: 0, targets: [...(from.get(root) ?? [])].sort(byKey) }];
    holds.set(root, []);
    while (work.length > 0) {
      const frame = work[work.length - 1];
      if (frame.next < frame.targets.length) {
        const target = frame.targets[frame.next++];
        if (claimed.has(target)) continue;
        claimed.add(target);
        holds.get(frame.id)!.push(target);
        holds.set(target, []);
        work.push({ id: target, next: 0, targets: [...(from.get(target) ?? [])].sort(byKey) });
        continue;
      }
      work.pop();
      finished.push(frame.id);
    }
  }
  const height = new Map<number, number>();
  for (const id of finished) {
    const held = holds.get(id)!.reduce((sum, each) => sum + height.get(each)!, 0);
    height.set(id, Math.max(cardsOf.get(id)!.length, held));
  }

  // Rows: each band from its start, the bands it holds stacked from its top, its cards centered.
  const placed: Placed[] = [];
  const bands: { id: number; start: number }[] = [];
  let top = 0;
  for (const root of roots) {
    bands.push({ id: root, start: top });
    top += height.get(root)!;
  }
  while (bands.length > 0) {
    const { id, start } = bands.pop()!;
    const own = cardsOf.get(id)!;
    const first = start + Math.floor((height.get(id)! - own.length) / 2);
    own.forEach((card, at) => placed.push({ card, column: columnOf.get(id)!, row: first + at }));
    let next = start;
    for (const each of holds.get(id)!) {
      bands.push({ id: each, start: next });
      next += height.get(each)!;
    }
  }
  return { placed: placed.sort((a, b) => a.row - b.row || a.column - b.column) };
}

/** The cards shown that have no blocked-by or child link, either way, to another card shown: the
 *  cards **Hide unlinked** leaves out. */
export function unlinkedCount(board: Board, showDone: boolean): number {
  const { cards, links } = analyze(board, showDone);
  const linked = new Set(links.flatMap((each) => [each.from, each.to]));
  return cards.filter((card) => !linked.has(card.item_id)).length;
}

/** An arrow from a blocker's or child's card to the card waiting on it. `cleared` when it no longer
 *  makes that card wait, as `blockersLeft` decides; `cycle` when both cards are in one cycle. */
export type GraphEdge = { from: string; to: string; cleared: boolean; cycle: boolean };

/** One edge per linked pair of cards shown, in board order. `cleared` reads the whole board, hidden
 *  Done cards included. */
export function graphEdges(board: Board, showDone: boolean): GraphEdge[] {
  const { links, component } = analyze(board, showDone);
  const left = new Map<string, IssueLink[]>();
  return links.map(({ from, to, card }) => {
    if (!left.has(to)) left.set(to, blockersLeft(board, card));
    return { from, to, cleared: !left.get(to)!.some((each) => each.item_id === from), cycle: component.get(from) === component.get(to) };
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
 *  with nothing left to wait on, free to make Ready. */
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

/** The room in px the Graph leaves left of its leftmost column. An upward arrow between two cards of
 *  that column bows up to 30.75px out, half its stroke included, and nothing left of a scroll area's
 *  start can be scrolled to. */
export const GRAPH_LEFT_ROOM = 32;

const round = (value: number) => Math.round(value * 10) / 10;

/** An SVG path from the box of a blocker or child to the waiting card's box. Boxes side by side: it
 *  leaves the first by the edge facing the waiting card and ends on the waiting card's facing edge.
 *  Boxes in one column, as in a cycle: it leaves and enters by the right edge when it runs down and
 *  by the left edge when it runs up, bowing into the gap beside the column, so the two arrows of a
 *  two-card cycle neither lie on each other nor pass behind a card. */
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
