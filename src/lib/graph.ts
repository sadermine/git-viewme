// The Graph view's layout, worked out from the board the interface already holds. Plain TypeScript
// so `npm test` runs it. Every readiness answer comes from board.ts, so the Graph cannot disagree
// with the Readiness view or the Up next panel.
import { blockersLeft, couldBeReady, laneOf, upNext } from './board.ts';
import type { Board, Card, IssueLink } from './types';

/** One row of the Graph: the children of one parent issue, or of none, with one list of cards per
 *  board column, in board order. `parent` is null for the No parent row. */
export type GraphRow = { key: string; parent: IssueLink | null; cells: Card[][] };

/** The key of a parent's row: repository and number together, because two repositories on one
 *  project can share a number. */
function parentKey(link: IssueLink): string {
  return `${link.repository}#${link.number}`;
}

const NO_PARENT = '';

/** The Graph's rows, each parent's in the order its first child appears on the board (lanes left to
 *  right, cards top to bottom), then the No parent row, which is always present. Every card on the
 *  board is in exactly one cell, so a parent that is itself a card is placed by its own parent. */
export function graphRows(board: Board): GraphRow[] {
  const rows = new Map<string, GraphRow>();
  const width = board.columns.length;
  const row = (key: string, parent: IssueLink | null): GraphRow => {
    let found = rows.get(key);
    if (found === undefined) {
      found = { key, parent, cells: Array.from({ length: width }, () => []) };
      rows.set(key, found);
    }
    return found;
  };
  board.columns.forEach((column, index) => {
    for (const card of column.cards) {
      const target = card.parent === null ? row(NO_PARENT, null) : row(parentKey(card.parent), card.parent);
      target.cells[index].push(card);
    }
  });
  const noParent = row(NO_PARENT, null);
  rows.delete(NO_PARENT);
  return [...rows.values(), noParent];
}

/** An arrow from the blocker's card to the card it blocks. `cleared` when the blocker no longer
 *  makes the card wait, as `blockersLeft` decides. */
export type GraphEdge = { from: string; to: string; cleared: boolean };

/** One edge per blocked-by link whose blocker is a card on the board, in board order. */
export function graphEdges(board: Board): GraphEdge[] {
  const edges: GraphEdge[] = [];
  for (const card of board.columns.flatMap((column) => column.cards)) {
    const left = blockersLeft(board, card);
    for (const link of card.blocked_by) {
      if (link.item_id === null || laneOf(board, link.item_id) === undefined) continue;
      edges.push({ from: link.item_id, to: card.item_id, cleared: !left.includes(link) });
    }
  }
  return edges;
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

/** An SVG path from the blocker's box to the waiting card's box. It leaves the blocker by the edge
 *  facing the waiting card and ends on the waiting card's facing edge: sideways when the boxes do not
 *  overlap across, otherwise up or down. */
export function arrowPath(from: Rect, to: Rect): string {
  const fromRight = from.x + from.width;
  const toRight = to.x + to.width;
  const fromMid = { x: from.x + from.width / 2, y: from.y + from.height / 2 };
  const toMid = { x: to.x + to.width / 2, y: to.y + to.height / 2 };
  let start: { x: number; y: number };
  let end: { x: number; y: number };
  let horizontal: boolean;
  if (to.x >= fromRight) {
    [start, end, horizontal] = [{ x: fromRight, y: fromMid.y }, { x: to.x, y: toMid.y }, true];
  } else if (toRight <= from.x) {
    [start, end, horizontal] = [{ x: from.x, y: fromMid.y }, { x: toRight, y: toMid.y }, true];
  } else if (toMid.y >= fromMid.y) {
    [start, end, horizontal] = [{ x: fromMid.x, y: from.y + from.height }, { x: toMid.x, y: to.y }, false];
  } else {
    [start, end, horizontal] = [{ x: fromMid.x, y: from.y }, { x: toMid.x, y: to.y + to.height }, false];
  }
  const bend = Math.max(24, Math.abs(horizontal ? end.x - start.x : end.y - start.y) / 2);
  const sign = horizontal ? Math.sign(end.x - start.x) || 1 : Math.sign(end.y - start.y) || 1;
  const c1 = horizontal ? { x: start.x + sign * bend, y: start.y } : { x: start.x, y: start.y + sign * bend };
  const c2 = horizontal ? { x: end.x - sign * bend, y: end.y } : { x: end.x, y: end.y - sign * bend };
  const point = (p: { x: number; y: number }) => `${round(p.x)} ${round(p.y)}`;
  return `M ${point(start)} C ${point(c1)}, ${point(c2)}, ${point(end)}`;
}
