import assert from 'node:assert/strict';
import { test } from 'node:test';
import { placeCard } from '../src/lib/board.ts';
import { arrowPath, graphEdges, graphMarks, graphRows } from '../src/lib/graph.ts';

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

/** A board whose lanes are given as [name, cards]; each lane's option ID is its name. */
function board(...columns) {
  return {
    project_id: 'P',
    status_field_id: 'F',
    columns: columns.map(([name, cards]) => ({ name, option_id: name, cards })),
  };
}

/** Each row as its label and its cells' card IDs. */
const layout = (rows) => rows.map((row) => [row.parent === null ? 'No parent' : row.key, row.cells.map((cell) => cell.map((each) => each.item_id))]);

test('graphRows gives one row per parent, in the order its first child appears, and No parent last', () => {
  const epic = link(1);
  const other = link(2);
  const shown = board(
    ['Backlog', [card('c3', { parent: other }), card('c4')]],
    ['Ready', [card('c5', { parent: epic }), card('c6', { parent: other })]],
  );
  assert.deepEqual(layout(graphRows(shown)), [
    ['o/r#2', [['c3'], ['c6']]],
    ['o/r#1', [[], ['c5']]],
    ['No parent', [['c4'], []]],
  ]);
});

test('graphRows has one column per lane, in board order, the app lane of items with no status included', () => {
  const shown = {
    project_id: 'P',
    status_field_id: 'F',
    columns: [
      { name: 'No status', option_id: null, cards: [card('c1')] },
      { name: 'Todo', option_id: 'todo', cards: [] },
      { name: 'Done', option_id: 'done', cards: [card('c2')] },
    ],
  };
  assert.deepEqual(layout(graphRows(shown)), [['No parent', [['c1'], [], ['c2']]]]);
});

test('graphRows always shows the No parent row, even when it is empty', () => {
  const shown = board(['Todo', [card('c1', { parent: link(9) })]]);
  assert.deepEqual(layout(graphRows(shown)), [
    ['o/r#9', [['c1']]],
    ['No parent', [[]]],
  ]);
});

test('graphRows puts a draft, which has no issue and so no parent, in No parent', () => {
  const draft = card('draft', { number: null });
  const shown = board(['Todo', [draft]]);
  const rows = graphRows(shown);
  assert.equal(rows.length, 1);
  assert.equal(rows[0].parent, null);
  assert.deepEqual(rows[0].cells, [[draft]]);
});

test('graphRows gives an issue whose parent is not on the board a row labeled from the link', () => {
  const away = link(42, null, { title: 'Epic elsewhere' });
  const shown = board(['Todo', [card('c1', { parent: away })]]);
  const [row] = graphRows(shown);
  assert.equal(row.parent.number, 42);
  assert.equal(row.parent.title, 'Epic elsewhere');
  assert.deepEqual(row.cells.map((cell) => cell.map((each) => each.item_id)), [['c1']]);
});

test('graphRows keeps two parents with one number in different repositories in two rows', () => {
  const shown = board([
    'Todo',
    [card('c1', { parent: link(7, null, { repository: 'o/a' }) }), card('c2', { parent: link(7, null, { repository: 'o/b' }) })],
  ]);
  assert.deepEqual(layout(graphRows(shown)), [
    ['o/a#7', [['c1']]],
    ['o/b#7', [['c2']]],
    ['No parent', [[]]],
  ]);
});

test('graphRows places a parent that is itself a card by its own parent', () => {
  const shown = board(['Todo', [card('c1'), card('c2', { parent: link(1, 'c1') })]]);
  assert.deepEqual(layout(graphRows(shown)), [
    ['o/r#1', [['c2']]],
    ['No parent', [['c1']]],
  ]);
});

test('graphRows places each of 60 cards exactly once', () => {
  const parents = [link(1001), link(1002), link(1003), null];
  const lanes = ['Backlog', 'Ready', 'In progress', 'Done'].map((name, lane) => [
    name,
    Array.from({ length: 15 }, (_, index) => card(`c${lane * 15 + index + 1}`, { parent: parents[index % parents.length] })),
  ]);
  const placed = graphRows(board(...lanes)).flatMap((row) => row.cells.flat().map((each) => each.item_id));
  assert.equal(placed.length, 60);
  assert.equal(new Set(placed).size, 60);
});

/** Ready X blocked by In progress Y, with Y's link built by `blocker`. */
function chain(blocker = link(2, 'y')) {
  return board(['Ready', [card('x1', { blocked_by: [blocker] })]], ['In progress', [card('y2')]], ['Done', []]);
}

test('graphEdges runs an arrow from an open blocker to the card it blocks, and the card cannot start', () => {
  const shown = chain(link(2, 'y2'));
  assert.deepEqual(graphEdges(shown), [{ from: 'y2', to: 'x1', cleared: false }]);
  assert.equal(graphMarks(shown).get('x1'), undefined);
});

test('graphEdges clears the arrow from a closed blocker, and the card can start', () => {
  const shown = chain(link(2, 'y2', { state: 'closed' }));
  assert.deepEqual(graphEdges(shown), [{ from: 'y2', to: 'x1', cleared: true }]);
  assert.deepEqual(graphMarks(shown).get('x1'), { kind: 'start', high: false });
});

test('graphEdges clears the arrow from a blocker moved to a Done lane, and the card can start', () => {
  const shown = chain(link(2, 'y2'));
  placeCard(shown, 'y2', 'Done');
  assert.deepEqual(graphEdges(shown), [{ from: 'y2', to: 'x1', cleared: true }]);
  assert.deepEqual(graphMarks(shown).get('x1'), { kind: 'start', high: false });
});

test('graphEdges draws no arrow from a blocker that is not on the board', () => {
  const shown = chain(link(99, null));
  assert.deepEqual(graphEdges(shown), []);
  assert.equal(graphMarks(shown).get('x1'), undefined);
});

test('graphMarks marks a Backlog card with no blocker left free and a high Ready card high', () => {
  const shown = board(
    ['Backlog', [card('b1'), card('b2', { blocked_by: [link(3, 'r3')] })]],
    ['Ready', [card('r3', { labels: ['high'] })]],
  );
  const marks = graphMarks(shown);
  assert.deepEqual(marks.get('b1'), { kind: 'free' });
  assert.equal(marks.get('b2'), undefined);
  assert.deepEqual(marks.get('r3'), { kind: 'start', high: true });
});

/** The first and last points of a path `arrowPath` gives. */
function ends(path) {
  const numbers = path.match(/-?\d+(\.\d+)?/g).map(Number);
  return { start: numbers.slice(0, 2), end: numbers.slice(-2) };
}

test('arrowPath runs from the right edge of a blocker to the left edge of a card to its right', () => {
  const path = arrowPath({ x: 0, y: 0, width: 100, height: 40 }, { x: 200, y: 100, width: 100, height: 60 });
  assert.deepEqual(ends(path), { start: [100, 20], end: [200, 130] });
});

test('arrowPath runs from the left edge of a blocker to the right edge of a card to its left', () => {
  const path = arrowPath({ x: 200, y: 0, width: 100, height: 40 }, { x: 0, y: 0, width: 100, height: 40 });
  assert.deepEqual(ends(path), { start: [200, 20], end: [100, 20] });
});

test('arrowPath runs down from a blocker to a card below it in the same column', () => {
  const path = arrowPath({ x: 0, y: 0, width: 100, height: 40 }, { x: 0, y: 60, width: 100, height: 40 });
  assert.deepEqual(ends(path), { start: [50, 40], end: [50, 60] });
});

test('arrowPath runs up from a blocker to a card above it in the same column', () => {
  const path = arrowPath({ x: 0, y: 60, width: 100, height: 40 }, { x: 0, y: 0, width: 100, height: 40 });
  assert.deepEqual(ends(path), { start: [50, 60], end: [50, 40] });
});
