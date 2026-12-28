import assert from 'node:assert/strict';
import { test } from 'node:test';
import { placeCard } from '../src/lib/board.ts';
import { GRAPH_LEFT_ROOM, arrowPath, doneCount, graphCycles, graphEdges, graphLayout, graphMarks, unlinkedCount } from '../src/lib/graph.ts';

const link = (number, item_id = null, { repository = 'o/r', state = 'open', title = `Issue ${number}` } = {}) => ({
  number,
  title,
  state,
  repository,
  item_id,
});

/** A card with the given ID, an issue number taken from it, and optional parent, blockers and
 *  children. */
const card = (id, { parent = null, blocked_by = [], children = [], number = Number(id.replace(/\D/g, '')) || null, labels = [] } = {}) => ({
  item_id: id,
  title: id,
  number,
  url: `https://github.com/o/r/issues/${id}`,
  labels,
  parent,
  blocked_by,
  children,
});

/** A blocked-by or child link to the card with ID `id`. */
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
  assert.deepEqual(cells(graphLayout(shown, true, false)), { c1: [0, 0], c2: [1, 0], c3: [2, 0] });
});

test('graphLayout puts a card with blockers at columns 0 and 1 in column 2', () => {
  const shown = board(['Ready', [card('c1'), card('c2', { blocked_by: [on('c1')] }), card('c3', { blocked_by: [on('c1'), on('c2')] })]]);
  assert.equal(cells(graphLayout(shown, true, false)).c3[0], 2);
});

test("graphLayout keeps every card's column when a blocker is closed or moved to Done", () => {
  const make = (state) =>
    board(['Ready', [card('c1'), card('c2', { blocked_by: [on('c1', { state })] }), card('c3', { blocked_by: [on('c2')] }), card('c4')]], ['Done', []]);
  /** Each placed card as ID to its column, since a move can change a card's row. */
  const columns = (layout) => Object.fromEntries(layout.placed.map((each) => [each.card.item_id, each.column]));
  const before = columns(graphLayout(make('open'), true, false));
  assert.deepEqual(columns(graphLayout(make('closed'), true, false)), before);
  const moved = make('open');
  placeCard(moved, 'c1', 'Done');
  placeCard(moved, 'c2', 'Done');
  assert.deepEqual(columns(graphLayout(moved, true, false)), before);
});

test('graphLayout places a card whose only blocker is not on the board at column 0', () => {
  const shown = board(['Ready', [card('c1', { blocked_by: [link(99)] }), card('c2', { blocked_by: [on('c9')] })]]);
  assert.deepEqual(cells(graphLayout(shown, true, false)), { c1: [0, 0], c2: [0, 1] });
  assert.deepEqual(graphLayout(shown, true, true).placed, []);
});

test('graphLayout puts a two-card cycle in one column and what it blocks one to the right', () => {
  const shown = board(['Ready', [card('c1', { blocked_by: [on('c2')] }), card('c2', { blocked_by: [on('c1')] }), card('c3', { blocked_by: [on('c2')] })]]);
  const at = cells(graphLayout(shown, true, false));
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
  const at = cells(graphLayout(shown, true, false));
  assert.deepEqual([at.c0[0], at.c1[0], at.c2[0], at.c3[0], at.c4[0]], [0, 1, 1, 1, 2]);
});

test('a blocked-by link from a card to itself is ignored', () => {
  const shown = board(['Ready', [card('c1', { blocked_by: [on('c1')] })]]);
  assert.deepEqual(graphEdges(shown, true), []);
  assert.deepEqual(cells(graphLayout(shown, true, false)), { c1: [0, 0] });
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
  const keys = graphLayout(shown, true, false).placed.map((each) => `${each.column},${each.row}`);
  assert.equal(new Set(keys).size, keys.length);
});

test('graphLayout places every card shown once, a draft and a pull request included', () => {
  const draft = { ...card('d1'), number: null };
  const pull = { ...card('p1'), url: 'https://github.com/o/r/pull/1' };
  const shown = board(['Backlog', [card('c1'), draft, card('c2'), pull, card('c3', { blocked_by: [on('c2')] })]]);
  const layout = graphLayout(shown, true, false);
  assert.deepEqual(Object.keys(layout), ['placed']);
  const ids = layout.placed.map((each) => each.card.item_id);
  assert.deepEqual(ids.toSorted(), ['c1', 'c2', 'c3', 'd1', 'p1']);
  assert.deepEqual(Object.keys(cells(graphLayout(shown, true, true))).sort(), ['c2', 'c3']);
  assert.equal(unlinkedCount(shown, true), 3);
});

test('graphLayout gives each of 60 cards in a chain once', () => {
  const cards = Array.from({ length: 60 }, (_, at) => card(`c${at + 1}`, { blocked_by: at === 0 ? [] : [on(`c${at}`)] }));
  const shown = board(['Backlog', cards.slice(0, 30)], ['Ready', cards.slice(30)]);
  const layout = graphLayout(shown, true, false);
  const ids = layout.placed.map((each) => each.card.item_id);
  assert.equal(ids.length, 60);
  assert.equal(new Set(ids).size, 60);
  assert.equal(cells(layout).c60[0], 59);
});

test('a Ready card blocked by an In progress card gets an arrow that is not cleared and cannot start', () => {
  const shown = board(['In progress', [card('c1')]], ['Ready', [card('c2', { blocked_by: [on('c1')] })]], ['Done', []]);
  assert.deepEqual(graphEdges(shown, true), [{ from: 'c1', to: 'c2', cleared: false, cycle: false }]);
  assert.equal(graphMarks(shown).get('c2'), undefined);
});

test('a closed blocker clears its arrow and the card can start', () => {
  const shown = board(['In progress', [card('c1')]], ['Ready', [card('c2', { blocked_by: [on('c1', { state: 'closed' })] })]]);
  assert.equal(graphEdges(shown, true)[0].cleared, true);
  assert.deepEqual(graphMarks(shown).get('c2'), { kind: 'start', high: false });
});

test('a blocker moved to Done clears its arrow and the card can start', () => {
  const shown = board(['In progress', [card('c1')]], ['Ready', [card('c2', { blocked_by: [on('c1')] })]], ['Done', []]);
  placeCard(shown, 'c1', 'Done');
  assert.equal(graphEdges(shown, true)[0].cleared, true);
  assert.deepEqual(graphMarks(shown).get('c2'), { kind: 'start', high: false });
});

test('a blocker not on the board gives no arrow', () => {
  const shown = board(['Ready', [card('c1', { blocked_by: [link(99), link(98, 'gone')] })]]);
  assert.deepEqual(graphEdges(shown, true), []);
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
    graphEdges(shown, true).map((each) => [each.from, each.to, each.cycle]),
    [
      ['c2', 'c1', true],
      ['c1', 'c2', true],
      ['c2', 'c3', false],
    ],
  );
  const cycles = graphCycles(shown, true);
  assert.deepEqual(cycles.get('c1')?.map((each) => each.item_id), ['c2']);
  assert.deepEqual(cycles.get('c2')?.map((each) => each.item_id), ['c1']);
  assert.equal(cycles.has('c3'), false);
});

test('a parent is one column right of its child, with one edge from child to parent', () => {
  const shown = board(['Ready', [card('c1', { children: [on('c2')] })]], ['In progress', [card('c2', { parent: on('c1') })]]);
  assert.deepEqual(cells(graphLayout(shown, true, false)), { c2: [0, 0], c1: [1, 0] });
  assert.deepEqual(graphEdges(shown, true), [{ from: 'c2', to: 'c1', cleared: false, cycle: false }]);
  assert.equal(graphMarks(shown).get('c1'), undefined);
});

test('the edge from a child is cleared once the child is moved to Done', () => {
  const shown = board(['Ready', [card('c1', { children: [on('c2')] })]], ['In progress', [card('c2')]], ['Done', []]);
  placeCard(shown, 'c2', 'Done');
  assert.deepEqual(graphEdges(shown, true), [{ from: 'c2', to: 'c1', cleared: true, cycle: false }]);
  assert.deepEqual(graphMarks(shown).get('c1'), { kind: 'start', high: false });
});

test('a card that is both child and blocker of one card gives one edge, not cleared', () => {
  const shown = board(['Ready', [card('c1', { children: [on('c2')], blocked_by: [on('c2')] })]], ['In progress', [card('c2')]]);
  assert.deepEqual(graphEdges(shown, true), [{ from: 'c2', to: 'c1', cleared: false, cycle: false }]);
});

test('a parent linked to nothing but its child is not unlinked, and neither is the child', () => {
  const shown = board(['Ready', [card('c1', { children: [on('c2')] }), card('c2'), card('c3')]]);
  assert.equal(unlinkedCount(shown, true), 1);
  assert.deepEqual(Object.keys(cells(graphLayout(shown, true, true))).sort(), ['c1', 'c2']);
});

test('a child blocked by its own parent is a cycle and the layout still returns', () => {
  const shown = board(['Ready', [card('c1', { children: [on('c2')] }), card('c2', { blocked_by: [on('c1')] })]]);
  assert.deepEqual(
    graphEdges(shown, true).map((each) => [each.from, each.to, each.cycle]),
    [
      ['c2', 'c1', true],
      ['c1', 'c2', true],
    ],
  );
  const cycles = graphCycles(shown, true);
  assert.deepEqual(cycles.get('c1')?.map((each) => each.item_id), ['c2']);
  assert.deepEqual(cycles.get('c2')?.map((each) => each.item_id), ['c1']);
  assert.deepEqual(cells(graphLayout(shown, true, false)), { c1: [0, 0], c2: [0, 1] });
});

test('with Done hidden a parent whose only child is in Done sits at column 0 with no arrow and can start', () => {
  const shown = board(['Ready', [card('c1', { children: [on('c2')] })]], ['Done', [card('c2')]]);
  assert.deepEqual(cells(graphLayout(shown, false, false)), { c1: [0, 0] });
  assert.deepEqual(graphEdges(shown, false), []);
  assert.deepEqual(graphMarks(shown).get('c1'), { kind: 'start', high: false });
});

/** The start and end points of a path from arrowPath. */
test('with Done hidden a Done card is not placed, and every other card is placed once', () => {
  const shown = board(
    ['Ready', [card('c1', { blocked_by: [on('c4')] }), card('c2'), card('c3', { blocked_by: [on('c1')] })]],
    ['Done', [card('c4'), card('c5'), card('c6', { blocked_by: [on('c2')] })]],
  );
  const ids = graphLayout(shown, false, false).placed.map((each) => each.card.item_id);
  assert.deepEqual(ids.toSorted(), ['c1', 'c2', 'c3']);
});

test('with Done hidden a Ready card blocked only by a Done card sits at column 0 with no arrow and can start', () => {
  const shown = board(['Ready', [card('c1', { blocked_by: [on('c2')] })]], ['Done', [card('c2')]]);
  assert.deepEqual(cells(graphLayout(shown, false, false)), { c1: [0, 0] });
  assert.deepEqual(graphEdges(shown, false), []);
  assert.deepEqual(graphMarks(shown).get('c1'), { kind: 'start', high: false });
});

test('with Done hidden a chain Done A, B, C puts B in column 0 and C in column 1', () => {
  const shown = board(['Backlog', [card('c2', { blocked_by: [on('c1')] }), card('c3', { blocked_by: [on('c2')] })]], ['Done', [card('c1')]]);
  assert.deepEqual(cells(graphLayout(shown, false, false)), { c2: [0, 0], c3: [1, 0] });
  assert.deepEqual(cells(graphLayout(shown, true, false)), { c1: [0, 0], c2: [1, 0], c3: [2, 0] });
});

test('with Done hidden a card whose only link is that it blocks a Done card is unlinked', () => {
  const shown = board(['Ready', [card('c1')]], ['Done', [card('c2', { blocked_by: [on('c1')] })]]);
  assert.deepEqual(cells(graphLayout(shown, false, false)), { c1: [0, 0] });
  assert.deepEqual(graphLayout(shown, false, true).placed, []);
  assert.equal(unlinkedCount(shown, false), 1);
  assert.equal(unlinkedCount(shown, true), 0);
  assert.deepEqual(cells(graphLayout(shown, true, false)), { c1: [0, 0], c2: [1, 0] });
});

test('with Done hidden no arrow starts or ends at a Done card and a cycle through Done is not marked', () => {
  const shown = board(
    ['Ready', [card('c1', { blocked_by: [on('c2')] }), card('c3', { blocked_by: [on('c4')] })]],
    ['Done', [card('c2', { blocked_by: [on('c1')] }), card('c4')]],
  );
  assert.deepEqual(graphEdges(shown, false), []);
  assert.equal(graphCycles(shown, false).size, 0);
  assert.deepEqual(graphCycles(shown, true).get('c1')?.map((each) => each.item_id), ['c2']);
});

test('with Done hidden a card moved to Done leaves the layout and the card it blocked moves to column 0 and can start', () => {
  const shown = board(['In progress', [card('c1')]], ['Ready', [card('c2', { blocked_by: [on('c1')] })]], ['Done', []]);
  assert.deepEqual(cells(graphLayout(shown, false, false)), { c1: [0, 0], c2: [1, 0] });
  assert.equal(graphMarks(shown).get('c2'), undefined);
  placeCard(shown, 'c1', 'Done');
  assert.deepEqual(cells(graphLayout(shown, false, false)), { c2: [0, 0] });
  assert.deepEqual(graphLayout(shown, false, true).placed, []);
  assert.deepEqual(graphMarks(shown).get('c2'), { kind: 'start', high: false });
});

// The Graph's legend shows its Cleared entry while an arrow drawn from graphEdges is cleared.
test('a Done card that blocks a Ready card gives a cleared arrow only with Done shown', () => {
  const shown = board(['Ready', [card('c1', { blocked_by: [on('c2')] })]], ['Done', [card('c2')]]);
  assert.equal(graphEdges(shown, false).some((edge) => edge.cleared), false);
  assert.deepEqual(graphEdges(shown, true), [{ from: 'c2', to: 'c1', cleared: true, cycle: false }]);
});

test('with Done hidden a closed blocker in In progress gives a cleared arrow', () => {
  const shown = board(['In progress', [card('c1')]], ['Ready', [card('c2', { blocked_by: [on('c1', { state: 'closed' })] })]], ['Done', []]);
  assert.deepEqual(graphEdges(shown, false), [{ from: 'c1', to: 'c2', cleared: true, cycle: false }]);
});

test('with Done shown moving a blocker to Done turns its arrow from not cleared to cleared', () => {
  const shown = board(['In progress', [card('c1')]], ['Ready', [card('c2', { blocked_by: [on('c1')] })]], ['Done', []]);
  assert.deepEqual(graphEdges(shown, true).map((edge) => edge.cleared), [false]);
  placeCard(shown, 'c1', 'Done');
  assert.deepEqual(graphEdges(shown, true).map((edge) => edge.cleared), [true]);
});

test('a closed blocker inside a two-card cycle gives an arrow that is both cleared and a cycle arrow', () => {
  const shown = board(['Ready', [card('c1', { blocked_by: [on('c2', { state: 'closed' })] }), card('c2', { blocked_by: [on('c1')] })]]);
  assert.deepEqual(graphEdges(shown, true).find((edge) => edge.from === 'c2'), { from: 'c2', to: 'c1', cleared: true, cycle: true });
});

/** The example board of #127. The first lane is the app's own lane of items with no status. */
function example() {
  const draft = { ...card('draft'), number: null };
  return {
    project_id: 'P',
    status_field_id: 'F',
    columns: [
      { name: 'No status', option_id: null, cards: [card('99')] },
      { name: 'Backlog', option_id: 'Backlog', cards: [card('97'), draft, card('92', { blocked_by: [on('90')] })] },
      {
        name: 'Ready',
        option_id: 'Ready',
        cards: [card('95'), card('81'), card('91', { blocked_by: [on('90')] }), card('93', { blocked_by: [on('90'), on('81')] })],
      },
      { name: 'In progress', option_id: 'In progress', cards: [card('90'), card('82', { blocked_by: [on('81')] }), card('83', { blocked_by: [on('82')] })] },
      { name: 'Done', option_id: 'Done', cards: [card('70')] },
    ],
  };
}

test('graphLayout lays the example board out in lane-ordered bands', () => {
  const linked = { 91: [1, 1], 90: [0, 2], 93: [1, 2], 92: [1, 3], 81: [0, 5], 82: [1, 5], 83: [2, 5] };
  const withoutDone = { 99: [0, 0], ...linked, 95: [0, 4], 97: [0, 6], draft: [0, 7] };
  assert.deepEqual(cells(graphLayout(example(), true, false)), { ...withoutDone, 70: [0, 8] });
  assert.deepEqual(cells(graphLayout(example(), false, false)), withoutDone);
  // 93 is blocked by 90 and 81, and 90 reaches it first: it sits in 90's band, rows 1 to 3, not in
  // 81's band, row 5.
  assert.deepEqual(cells(graphLayout(example(), false, true)), {
    91: [1, 0],
    90: [0, 1],
    93: [1, 1],
    92: [1, 2],
    81: [0, 3],
    82: [1, 3],
    83: [2, 3],
  });
  assert.equal(unlinkedCount(example(), false), 4);
  assert.equal(unlinkedCount(example(), true), 5);
});

test('graphLayout returns placed cards by row, then column', () => {
  const at = graphLayout(example(), true, false).placed.map((each) => [each.row, each.column]);
  assert.deepEqual(at, at.toSorted((a, b) => a[0] - b[0] || a[1] - b[1]));
});

test('graphLayout puts a card that blocks two cards on the upper of their rows', () => {
  const shown = board(['Ready', [card('c1'), card('c2', { blocked_by: [on('c1')] }), card('c3', { blocked_by: [on('c1')] })]]);
  assert.deepEqual(cells(graphLayout(shown, true, false)), { c1: [0, 0], c2: [1, 0], c3: [1, 1] });
});

test('graphLayout centers a card in its own band when the bands it holds differ in height', () => {
  // A holds B, whose band is rows 0 to 2, and C on row 3: A takes the middle of its band, row 1.
  const shown = board([
    'Ready',
    [
      card('a1'),
      card('b2', { blocked_by: [on('a1')] }),
      card('c3', { blocked_by: [on('a1')] }),
      card('d4', { blocked_by: [on('b2')] }),
      card('e5', { blocked_by: [on('b2')] }),
      card('f6', { blocked_by: [on('b2')] }),
    ],
  ]);
  const at = cells(graphLayout(shown, true, false));
  assert.deepEqual(at.a1, [0, 1]);
  assert.deepEqual(at.b2, [1, 1]);
  assert.deepEqual(at.c3, [1, 3]);
});

test('graphLayout orders unlinked cards No status, lanes right to left, then Done', () => {
  const shown = {
    project_id: 'P',
    status_field_id: 'F',
    columns: [
      { name: 'No status', option_id: null, cards: [card('c1')] },
      { name: 'Backlog', option_id: 'Backlog', cards: [card('c2')] },
      { name: 'Ready', option_id: 'Ready', cards: [card('c3')] },
      { name: 'In progress', option_id: 'In progress', cards: [card('c4')] },
      { name: 'Done', option_id: 'Done', cards: [card('c5')] },
    ],
  };
  assert.deepEqual(cells(graphLayout(shown, true, false)), { c1: [0, 0], c4: [0, 1], c3: [0, 2], c2: [0, 3], c5: [0, 4] });
});

test('graphLayout keeps two unlinked cards of one lane in lane order', () => {
  const shown = board(['Backlog', [card('c9'), card('c1')]]);
  assert.deepEqual(cells(graphLayout(shown, true, false)), { c9: [0, 0], c1: [0, 1] });
});

test('graphLayout stacks a two-card cycle in column 0 in key order', () => {
  const shown = board(['Backlog', [card('c1', { blocked_by: [on('c2')] })]], ['Ready', [card('c2', { blocked_by: [on('c1')] })]]);
  assert.deepEqual(cells(graphLayout(shown, true, false)), { c2: [0, 0], c1: [0, 1] });
});

test('graphLayout with unlinked cards hidden places nothing when no card is linked', () => {
  const shown = board(['Backlog', [card('c1'), card('c2')]], ['Ready', [card('c3')]]);
  assert.deepEqual(graphLayout(shown, true, true).placed, []);
  assert.equal(graphLayout(shown, true, false).placed.length, 3);
  assert.equal(unlinkedCount(shown, true), 3);
});

test('doneCount counts every lane named Done in any case and spacing, and no other lane', () => {
  const shown = board([' done ', [card('c1'), card('c2')]], ['DONE', [card('c3')]], ['Done soon', [card('c4')]], ['Ready', [card('c5')]]);
  assert.equal(doneCount(shown), 3);
});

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

/** The least x on a path from arrowPath, from 101 points along its curve. */
function leastX(path) {
  const [x0, , x1, , x2, , x3] = path.match(/-?[\d.]+/g).map(Number);
  const at = (t) => (1 - t) ** 3 * x0 + 3 * (1 - t) ** 2 * t * x1 + 3 * (1 - t) * t ** 2 * x2 + t ** 3 * x3;
  return Math.min(...Array.from({ length: 101 }, (_, step) => at(step / 100)));
}

test('arrowPath running up in the leftmost column stays inside the room the Graph leaves on its left', () => {
  const halfStroke = 0.75;
  /** How far left of the column the upward arrow reaches, with `apart` px between the cards' middles. */
  const reach = (apart) => {
    const top = { x: 0, y: 0, width: 260, height: 40 };
    return halfStroke - leastX(arrowPath({ ...top, y: apart }, top));
  };
  assert.equal(reach(160), reach(400), '160px apart is already the widest curve');
  for (const apart of [80, 160, 400]) {
    assert.ok(reach(apart) <= GRAPH_LEFT_ROOM, `${apart}px apart reaches ${reach(apart)}px left, past the ${GRAPH_LEFT_ROOM}px of room`);
  }
});
