import assert from 'node:assert/strict';
import { test } from 'node:test';
import { placeCard } from '../src/lib/board.ts';
import { arrowPath, graphCycles, graphEdges, graphLayout, graphMarks } from '../src/lib/graph.ts';

const link = (number, item_id = null, { repository = 'o/r', state = 'open', title = `Issue ${number}` } = {}) => ({
  number,
  title,
  state,
  repository,
  item_id,
});

/** A card with the given ID, an issue number taken from it, and optional parent and blockers. */
const card = (id, { parent = null, blocked_by = [], number = Number(id.replace(/\D/g, '')) || null, labels = [] } = {}) => ({
  item_id: id,
  title: id,
  number,
  url: `https://github.com/o/r/issues/${id}`,
  labels,
  parent,
  blocked_by,
});

/** A blocked-by link to the card with ID `id`. */
const on = (id, options) => link(Number(id.replace(/\D/g, '')), id, options);

/** A board whose lanes are given as [name, cards]; each lane's option ID is its name. */
function board(...columns) {
  return {
    project_id: 'P',
    status_field_id: 'F',
    columns: columns.map(([name, cards]) => ({ name, option_id: name, cards })),
  };
}

/** Each placed card as ID to [column, row]. */
const cells = (layout) => Object.fromEntries(layout.placed.map((each) => [each.card.item_id, [each.column, each.row]]));

test('graphLayout puts a chain A, B, C in columns 0, 1 and 2 on one row', () => {
  const shown = board(['Backlog', [card('c3', { blocked_by: [on('c2')] }), card('c2', { blocked_by: [on('c1')] }), card('c1')]]);
  assert.deepEqual(cells(graphLayout(shown)), { c1: [0, 0], c2: [1, 0], c3: [2, 0] });
});

test('graphLayout puts a card with blockers at columns 0 and 1 in column 2', () => {
  const shown = board(['Ready', [card('c1'), card('c2', { blocked_by: [on('c1')] }), card('c3', { blocked_by: [on('c1'), on('c2')] })]]);
  assert.equal(cells(graphLayout(shown)).c3[0], 2);
});

test('graphLayout leaves every card where it was when a blocker is closed or moved to Done', () => {
  const make = (state) =>
    board(['Ready', [card('c1'), card('c2', { blocked_by: [on('c1', { state })] }), card('c3', { blocked_by: [on('c2')] })]], ['Done', []]);
  const before = cells(graphLayout(make('open')));
  assert.deepEqual(cells(graphLayout(make('closed'))), before);
  const moved = make('open');
  placeCard(moved, 'c1', 'Done');
  placeCard(moved, 'c2', 'Done');
  assert.deepEqual(cells(graphLayout(moved)), before);
});

test('graphLayout places a card whose only blocker is not on the board at column 0', () => {
  const shown = board(['Ready', [card('c1', { blocked_by: [link(99)] }), card('c2', { blocked_by: [on('c9')] })]]);
  const layout = graphLayout(shown);
  assert.deepEqual(cells(layout), { c1: [0, 0], c2: [0, 1] });
  assert.deepEqual(layout.loose, []);
});

test('graphLayout puts a two-card cycle in one column and what it blocks one to the right', () => {
  const shown = board(['Ready', [card('c1', { blocked_by: [on('c2')] }), card('c2', { blocked_by: [on('c1')] }), card('c3', { blocked_by: [on('c2')] })]]);
  const at = cells(graphLayout(shown));
  assert.equal(at.c1[0], at.c2[0]);
  assert.equal(at.c3[0], at.c1[0] + 1);
});

test('graphLayout returns for a three-card cycle with a tail', () => {
  const shown = board([
    'Ready',
    [
      card('c0'),
      card('c1', { blocked_by: [on('c0'), on('c3')] }),
      card('c2', { blocked_by: [on('c1')] }),
      card('c3', { blocked_by: [on('c2')] }),
      card('c4', { blocked_by: [on('c3')] }),
    ],
  ]);
  const at = cells(graphLayout(shown));
  assert.deepEqual([at.c0[0], at.c1[0], at.c2[0], at.c3[0], at.c4[0]], [0, 1, 1, 1, 2]);
});

test('a blocked-by link from a card to itself is ignored', () => {
  const shown = board(['Ready', [card('c1', { blocked_by: [on('c1')] })]]);
  assert.deepEqual(graphEdges(shown), []);
  assert.deepEqual(cells(graphLayout(shown)), { c1: [0, 0] });
});

test('graphLayout gives no two placed cards the same column and row', () => {
  const shown = board([
    'Ready',
    [
      card('c1'),
      card('c2'),
      card('c3', { blocked_by: [on('c1'), on('c2')] }),
      card('c4', { blocked_by: [on('c1')] }),
      card('c5', { blocked_by: [on('c2')] }),
      card('c6', { blocked_by: [on('c3'), on('c4'), on('c5')] }),
      card('c7', { blocked_by: [on('c8')] }),
      card('c8', { blocked_by: [on('c7')] }),
    ],
  ]);
  const keys = graphLayout(shown).placed.map((each) => `${each.column},${each.row}`);
  assert.equal(new Set(keys).size, keys.length);
});

test('graphLayout lists a card with no links, a draft and a pull request as loose, and places a card that only blocks', () => {
  const draft = { ...card('d1'), number: null };
  const pull = { ...card('p1'), url: 'https://github.com/o/r/pull/1' };
  const shown = board(['Backlog', [card('c1'), draft, card('c2'), pull, card('c3', { blocked_by: [on('c2')] })]]);
  const layout = graphLayout(shown);
  assert.deepEqual(
    layout.loose.map((each) => each.item_id),
    ['c1', 'd1', 'p1'],
  );
  assert.deepEqual(Object.keys(cells(layout)).sort(), ['c2', 'c3']);
});

test('graphLayout gives each of 60 cards in a chain once', () => {
  const cards = Array.from({ length: 60 }, (_, at) => card(`c${at + 1}`, { blocked_by: at === 0 ? [] : [on(`c${at}`)] }));
  const shown = board(['Backlog', cards.slice(0, 30)], ['Ready', cards.slice(30)]);
  const layout = graphLayout(shown);
  const ids = [...layout.placed.map((each) => each.card.item_id), ...layout.loose.map((each) => each.item_id)];
  assert.equal(ids.length, 60);
  assert.equal(new Set(ids).size, 60);
  assert.equal(cells(layout).c60[0], 59);
});

test('a Ready card blocked by an In progress card gets an arrow that is not cleared and cannot start', () => {
  const shown = board(['In progress', [card('c1')]], ['Ready', [card('c2', { blocked_by: [on('c1')] })]], ['Done', []]);
  assert.deepEqual(graphEdges(shown), [{ from: 'c1', to: 'c2', cleared: false, cycle: false }]);
  assert.equal(graphMarks(shown).get('c2'), undefined);
});

test('a closed blocker clears its arrow and the card can start', () => {
  const shown = board(['In progress', [card('c1')]], ['Ready', [card('c2', { blocked_by: [on('c1', { state: 'closed' })] })]]);
  assert.equal(graphEdges(shown)[0].cleared, true);
  assert.deepEqual(graphMarks(shown).get('c2'), { kind: 'start', high: false });
});

test('a blocker moved to Done clears its arrow and the card can start', () => {
  const shown = board(['In progress', [card('c1')]], ['Ready', [card('c2', { blocked_by: [on('c1')] })]], ['Done', []]);
  placeCard(shown, 'c1', 'Done');
  assert.equal(graphEdges(shown)[0].cleared, true);
  assert.deepEqual(graphMarks(shown).get('c2'), { kind: 'start', high: false });
});

test('a blocker not on the board gives no arrow', () => {
  const shown = board(['Ready', [card('c1', { blocked_by: [link(99), link(98, 'gone')] })]]);
  assert.deepEqual(graphEdges(shown), []);
});

test('a Backlog card with no blocker left is free to make Ready', () => {
  const shown = board(['Backlog', [card('c1', { blocked_by: [on('c2', { state: 'closed' })] }), card('c2', { labels: ['high'] })]], ['Ready', [card('c3', { labels: ['High'] })]]);
  const marks = graphMarks(shown);
  assert.deepEqual(marks.get('c1'), { kind: 'free' });
  assert.deepEqual(marks.get('c3'), { kind: 'start', high: true });
});

test('both arrows of a two-card cycle are cycle arrows and each card names the other', () => {
  const shown = board(['Ready', [card('c1', { blocked_by: [on('c2')] }), card('c2', { blocked_by: [on('c1')] }), card('c3', { blocked_by: [on('c2')] })]]);
  assert.deepEqual(
    graphEdges(shown).map((each) => [each.from, each.to, each.cycle]),
    [
      ['c2', 'c1', true],
      ['c1', 'c2', true],
      ['c2', 'c3', false],
    ],
  );
  const cycles = graphCycles(shown);
  assert.deepEqual(cycles.get('c1')?.map((each) => each.item_id), ['c2']);
  assert.deepEqual(cycles.get('c2')?.map((each) => each.item_id), ['c1']);
  assert.equal(cycles.has('c3'), false);
});

/** The start and end points of a path from arrowPath. */
function ends(d) {
  const numbers = d.match(/-?\d+(\.\d+)?/g).map(Number);
  return { start: numbers.slice(0, 2), end: numbers.slice(-2) };
}

test('arrowPath between boxes side by side ends on their facing edges', () => {
  const { start, end } = ends(arrowPath({ x: 0, y: 0, width: 100, height: 40 }, { x: 200, y: 100, width: 100, height: 40 }));
  assert.deepEqual(start, [100, 20]);
  assert.deepEqual(end, [200, 120]);
});

test('arrowPath between boxes in one column starts and ends on the same side of both', () => {
  const top = { x: 0, y: 0, width: 100, height: 40 };
  const bottom = { x: 0, y: 80, width: 100, height: 40 };
  const down = ends(arrowPath(top, bottom));
  assert.deepEqual(down.start, [100, 20]);
  assert.deepEqual(down.end, [100, 100]);
  const up = ends(arrowPath(bottom, top));
  assert.deepEqual(up.start, [0, 100]);
  assert.deepEqual(up.end, [0, 20]);
});
