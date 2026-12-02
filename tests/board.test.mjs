import assert from 'node:assert/strict';
import { test } from 'node:test';
import { isFolded, moveTargets, placeCard, related, sections, unblocks, withPendingMoves } from '../src/lib/board.ts';

const card = (id) => ({
  item_id: id,
  title: id,
  number: null,
  url: `https://github.com/o/r/issues/${id}`,
  labels: [],
  parent: null,
  blocked_by: [],
});

/** A board as GitHub returns it: lane name to the card IDs in it. */
function board(lanes) {
  return {
    project_id: 'P',
    status_field_id: 'F',
    columns: Object.entries(lanes).map(([name, ids]) => ({ name, option_id: name, cards: ids.map(card) })),
  };
}

const lanes = (value) => Object.fromEntries(value.columns.map((column) => [column.name, column.cards.map((each) => each.item_id)]));

test('a board fetched during a move shows the card in the lane it is moving to', () => {
  const fetched = board({ Todo: ['a', 'b'], Done: ['c'] });
  withPendingMoves(fetched, { a: 'Done' });
  assert.deepEqual(lanes(fetched), { Todo: ['b'], Done: ['c', 'a'] });
});

test('a board GitHub already updated keeps the card where GitHub put it', () => {
  const fetched = board({ Todo: ['b'], Done: ['a', 'c'] });
  withPendingMoves(fetched, { a: 'Done' });
  assert.deepEqual(lanes(fetched), { Todo: ['b'], Done: ['a', 'c'] });
});

test('a refused move puts the card back at its old place', () => {
  const shown = board({ Todo: ['a', 'b'], Done: ['c'] });
  placeCard(shown, 'a', 'Done');
  assert.equal(placeCard(shown, 'a', 'Todo', 0), true);
  assert.deepEqual(lanes(shown), { Todo: ['a', 'b'], Done: ['c'] });
});

test('a card or lane that is not on the board is left alone', () => {
  const shown = board({ Todo: ['a'] });
  assert.equal(placeCard(shown, 'a', 'Gone'), false);
  assert.equal(placeCard(shown, 'z', 'Todo'), false);
  assert.deepEqual(lanes(shown), { Todo: ['a'] });
});

/** A board whose lanes are given as [name, option_id, card IDs], so a lane can have no option. */
function boardOf(...columns) {
  return {
    project_id: 'P',
    status_field_id: 'F',
    columns: columns.map(([name, option_id, ids]) => ({ name, option_id, cards: ids.map(card) })),
  };
}

const names = (columns) => columns.map((column) => column.name);

test('a Status field with no options gives a card no lane to move to', () => {
  const shown = boardOf(['No status', null, ['a']]);
  assert.deepEqual(moveTargets(shown, shown.columns[0]), []);
});

test('a card already in the only option lane has no lane to move to', () => {
  const shown = boardOf(['Todo', 'todo', ['a']]);
  assert.deepEqual(moveTargets(shown, shown.columns[0]), []);
});

test('a card with no status can move to every option lane, in board order, and not to its own lane', () => {
  const shown = boardOf(['No status', null, ['a']], ['Todo', 'todo', []], ['Done', 'done', []]);
  assert.deepEqual(names(moveTargets(shown, shown.columns[0])), ['Todo', 'Done']);
});

test('a card in one of two option lanes can move to the other one only', () => {
  const shown = boardOf(['No status', null, ['b']], ['Todo', 'todo', ['a']], ['Done', 'done', []]);
  assert.deepEqual(names(moveTargets(shown, shown.columns[1])), ['Done']);
});

/** A link to issue `number`, whose card is `itemId`, or null when it is not on the board. */
const link = (number, state, itemId) => ({ number, title: `Issue ${number}`, state, repository: 'o/r', item_id: itemId });

/** The two groups `related` returns, as arrays. */
const groups = ({ blockers, waiting }) => ({ blockers: [...blockers], waiting: [...waiting] });

/** Adds `links` as the blockers of the card with `id`. */
function blockedBy(value, id, ...links) {
  value.columns.flatMap((column) => column.cards).find((each) => each.item_id === id).blocked_by = links;
  return value;
}

/** Each section of the lane named `name` as its name and card IDs. */
const split = (value, name) =>
  sections(
    value,
    value.columns.find((column) => column.name === name),
  ).map((section) => [section.name, section.cards.map((each) => each.item_id)]);

test('a Ready card with no blocker can start', () => {
  const shown = board({ Ready: ['x'] });
  assert.deepEqual(split(shown, 'Ready'), [
    ['Can start', ['x']],
    ['Waiting', []],
  ]);
});

test('a Ready card blocked by an open issue in Ready is waiting', () => {
  const shown = blockedBy(board({ Ready: ['x', 'y'] }), 'x', link(2, 'open', 'y'));
  assert.deepEqual(split(shown, 'Ready'), [
    ['Can start', ['y']],
    ['Waiting', ['x']],
  ]);
});

test('a blocker closed but not in Done is cleared, so the card can start', () => {
  const shown = blockedBy(board({ Ready: ['x'], 'In progress': ['y'], Done: [] }), 'x', link(2, 'closed', 'y'));
  assert.deepEqual(split(shown, 'Ready')[0], ['Can start', ['x']]);
});

test('a blocker in Done but still open is cleared, so the card can start', () => {
  const shown = blockedBy(board({ Ready: ['x'], Done: ['y'] }), 'x', link(2, 'open', 'y'));
  assert.deepEqual(split(shown, 'Ready')[0], ['Can start', ['x']]);
});

test('a blocker not on the board counts by its state alone', () => {
  const shown = blockedBy(board({ Ready: ['x', 'z'] }), 'x', link(2, 'open', null));
  blockedBy(shown, 'z', link(3, 'closed', null));
  assert.deepEqual(split(shown, 'Ready'), [
    ['Can start', ['z']],
    ['Waiting', ['x']],
  ]);
});

test('an open parent with no blocker does not make a card wait', () => {
  const shown = board({ Ready: ['x'], Backlog: ['p'] });
  shown.columns[0].cards[0].parent = link(9, 'open', 'p');
  assert.deepEqual(split(shown, 'Ready')[0], ['Can start', ['x']]);
  assert.deepEqual(unblocks(shown, shown.columns[1].cards[0]), []);
});

test('Backlog splits into Unblocked and Blocked, both shown when one is empty', () => {
  const shown = blockedBy(board({ Backlog: ['a', 'b'], Ready: ['y'] }), 'a', link(2, 'open', 'y'));
  assert.deepEqual(split(shown, 'Backlog'), [
    ['Unblocked', ['b']],
    ['Blocked', ['a']],
  ]);
  assert.deepEqual(split(board({ Backlog: ['a'] }), 'Backlog'), [
    ['Unblocked', ['a']],
    ['Blocked', []],
  ]);
});

test('a lane is matched by its trimmed name in any case, and any other lane is not split', () => {
  const shown = blockedBy(board({ ' ready ': ['x'], Todo: ['y'], ' DONE ': [] }), 'x', link(2, 'open', 'y'));
  assert.deepEqual(split(shown, ' ready '), [
    ['Can start', []],
    ['Waiting', ['x']],
  ]);
  assert.deepEqual(split(shown, 'Todo'), [[null, ['y']]]);
  placeCard(shown, 'y', ' DONE ');
  assert.deepEqual(split(shown, ' ready ')[0], ['Can start', ['x']]);
});

test('the app lane of items with no status is never split, even when named Ready', () => {
  const shown = boardOf(['Ready', null, ['x']]);
  assert.deepEqual(split(shown, 'Ready'), [[null, ['x']]]);
});

test('a blocker lists the cards it unblocks, and each is related to the other', () => {
  const shown = blockedBy(board({ Backlog: ['x', 'w'], 'In progress': ['y'] }), 'x', link(2, 'open', 'y'));
  blockedBy(shown, 'w', link(2, 'open', 'y'));
  const y = shown.columns[1].cards[0];
  assert.deepEqual(
    unblocks(shown, y).map((each) => each.item_id),
    ['x', 'w'],
  );
  assert.deepEqual(groups(related(shown, 'x')), { blockers: ['y'], waiting: [] });
  assert.deepEqual(groups(related(shown, 'y')), { blockers: [], waiting: ['x', 'w'] });
  assert.deepEqual(groups(related(shown, null)), { blockers: [], waiting: [] });
});

test('related_keeps_the_cards_it_waits_on_apart_from_the_cards_waiting_on_it', () => {
  const shown = blockedBy(board({ Backlog: ['x', 'z'], Ready: ['y'] }), 'y', link(1, 'open', 'x'));
  blockedBy(shown, 'z', link(2, 'open', 'y'));
  assert.deepEqual(groups(related(shown, 'y')), { blockers: ['x'], waiting: ['z'] });
  blockedBy(shown, 'x', link(2, 'open', 'y'));
  assert.deepEqual(groups(related(shown, 'y')), { blockers: ['x'], waiting: ['z'] });
});

test('a cleared blocker unblocks nothing and relates to nothing', () => {
  const shown = blockedBy(board({ Ready: ['x'], Done: ['y'] }), 'x', link(2, 'open', 'y'));
  assert.deepEqual(unblocks(shown, shown.columns[1].cards[0]), []);
  assert.deepEqual(groups(related(shown, 'x')), { blockers: [], waiting: [] });
});

test('moving the blocker to Done on the board on screen lets the waiting card start', () => {
  const shown = blockedBy(board({ Ready: ['x'], 'In progress': ['y'], Done: [] }), 'x', link(2, 'open', 'y'));
  assert.deepEqual(split(shown, 'Ready')[1], ['Waiting', ['x']]);
  placeCard(shown, 'y', 'Done');
  assert.deepEqual(split(shown, 'Ready'), [
    ['Can start', ['x']],
    ['Waiting', []],
  ]);
});

const column = (name, option_id) => ({ name, option_id, cards: [] });

test('isFolded_in_lanes_every_lane_starts_open', () => {
  const none = new Set();
  for (const each of [column('Backlog', 'b'), column('Done', 'd'), column('No status', null)]) {
    assert.equal(isFolded(false, each, none), false, each.name);
  }
});

test('isFolded_in_readiness_only_a_done_lane_starts_folded', () => {
  const none = new Set();
  assert.equal(isFolded(true, column(' dOnE ', 'd'), none), true);
  for (const each of [column('Backlog', 'b'), column('Ready', 'r'), column('Done', null)]) {
    assert.equal(isFolded(true, each, none), false, each.name);
  }
});

test('isFolded_a_toggled_lane_is_the_opposite_of_how_it_starts', () => {
  assert.equal(isFolded(false, column('Backlog', 'b'), new Set(['b'])), true);
  assert.equal(isFolded(true, column('Done', 'd'), new Set(['d'])), false);
  assert.equal(isFolded(false, column('No status', null), new Set([''])), true);
});

test('isFolded_two_lanes_with_one_name_fold_apart', () => {
  const flipped = new Set(['one']);
  assert.equal(isFolded(false, column('Todo', 'one'), flipped), true);
  assert.equal(isFolded(false, column('Todo', 'two'), flipped), false);
});
