import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  BUILT_IN_TEMPLATE,
  INITIAL_VIEW,
  blockersLeft,
  couldBeReady,
  dismissRefusal,
  dragOver,
  isFolded,
  moveTargets,
  notDone,
  pickReason,
  placeCard,
  related,
  sections,
  seedFolds,
  setViewState,
  startsFolded,
  statusLabel,
  toggleFold,
  unblocks,
  upNext,
  viewState,
  withPendingMoves,
} from '../src/lib/board.ts';

const card = (id) => ({
  item_id: id,
  title: id,
  number: null,
  url: `https://github.com/o/r/issues/${id}`,
  labels: [],
  parent: null,
  blocked_by: [],
  children: [],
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

/** A dragover event that records whether it was canceled, which is how a browser offers a drop. */
function dragEvent() {
  return {
    canceled: false,
    preventDefault() {
      this.canceled = true;
    },
    dataTransfer: { dropEffect: 'none' },
  };
}

test('a card dragged over the lane of items with no status is not offered a drop', () => {
  const shown = boardOf(['No status', null, []], ['Todo', 'todo', ['a']]);
  const event = dragEvent();
  assert.equal(dragOver(event, 'a', shown.columns[0]), false);
  assert.equal(event.canceled, false);
  assert.equal(event.dataTransfer.dropEffect, 'none');
});

test('a card dragged over an option lane is offered a drop', () => {
  const shown = boardOf(['No status', null, ['a']], ['Todo', 'todo', []]);
  const event = dragEvent();
  assert.equal(dragOver(event, 'a', shown.columns[1]), true);
  assert.equal(event.canceled, true);
  assert.equal(event.dataTransfer.dropEffect, 'move');
});

test('a drag that is not a card is offered no drop on any lane', () => {
  const shown = boardOf(['Todo', 'todo', []]);
  const event = dragEvent();
  assert.equal(dragOver(event, null, shown.columns[0]), false);
  assert.equal(event.canceled, false);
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

/** Adds `links` as the children of the card with `id`. */
function parentOf(value, id, ...links) {
  value.columns.flatMap((column) => column.cards).find((each) => each.item_id === id).children = links;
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

test('a Ready card with an open child is in Waiting and not in upNext', () => {
  const shown = parentOf(board({ Ready: ['x'], 'In progress': ['y'] }), 'x', link(2, 'open', 'y'));
  assert.deepEqual(split(shown, 'Ready'), [
    ['Can start', []],
    ['Waiting', ['x']],
  ]);
  assert.deepEqual(upNext(shown), []);
});

test('a Ready card whose only child is closed but not in Done can start', () => {
  const shown = parentOf(board({ Ready: ['x'], 'In progress': ['y'], Done: [] }), 'x', link(2, 'closed', 'y'));
  assert.deepEqual(split(shown, 'Ready')[0], ['Can start', ['x']]);
});

test('a Ready card whose only child is open but in Done can start', () => {
  const shown = parentOf(board({ Ready: ['x'], Done: ['y'] }), 'x', link(2, 'open', 'y'));
  assert.deepEqual(split(shown, 'Ready')[0], ['Can start', ['x']]);
});

test('an open child not on the board keeps its parent in Waiting', () => {
  const shown = parentOf(board({ Ready: ['x'] }), 'x', link(2, 'open', null));
  assert.deepEqual(split(shown, 'Ready')[1], ['Waiting', ['x']]);
});

test('a Backlog card with an open child is in Blocked and not in couldBeReady', () => {
  const shown = parentOf(board({ Backlog: ['x'], 'In progress': ['y'] }), 'x', link(2, 'open', 'y'));
  assert.deepEqual(split(shown, 'Backlog'), [
    ['Unblocked', []],
    ['Blocked', ['x']],
  ]);
  assert.deepEqual(couldBeReady(shown), []);
});

test('a child lists its parent among the cards it unblocks, and does not wait on it', () => {
  const shown = parentOf(board({ Backlog: ['x'], Ready: ['y'] }), 'x', link(2, 'open', 'y'));
  const y = shown.columns[1].cards[0];
  y.parent = link(1, 'open', 'x');
  assert.deepEqual(
    unblocks(shown, y).map((each) => each.item_id),
    ['x'],
  );
  assert.deepEqual(groups(related(shown, 'x')), { blockers: ['y'], waiting: [] });
  assert.deepEqual(groups(related(shown, 'y')), { blockers: [], waiting: ['x'] });
  assert.deepEqual(split(shown, 'Ready')[0], ['Can start', ['y']]);
});

test('a card that is both a child and a blocker is returned once by blockersLeft', () => {
  const shown = parentOf(board({ Ready: ['x'], Backlog: ['y', 'z'] }), 'x', link(2, 'open', 'y'), link(4, 'open', null));
  blockedBy(shown, 'x', link(2, 'open', 'y'), link(3, 'open', 'z'), link(4, 'open', null));
  assert.deepEqual(
    blockersLeft(shown, shown.columns[0].cards[0]).map((each) => each.number),
    [3, 2, 4],
  );
});

test('a blocker and a child with one number in two repositories both count', () => {
  const shown = parentOf(board({ Ready: ['x'] }), 'x', link(2, 'open', null));
  blockedBy(shown, 'x', { ...link(2, 'open', null), repository: 'o/other' });
  assert.equal(blockersLeft(shown, shown.columns[0].cards[0]).length, 2);
});

test('a parent in Done waits on no child', () => {
  const shown = parentOf(board({ Ready: ['y'], Done: ['x'] }), 'x', link(2, 'open', 'y'));
  assert.deepEqual(blockersLeft(shown, shown.columns[1].cards[0]), []);
  assert.deepEqual(unblocks(shown, shown.columns[0].cards[0]), []);
});

test('moving the child to Done on the board on screen lets the parent start', () => {
  const shown = parentOf(board({ Ready: ['x'], 'In progress': ['y'], Done: [] }), 'x', link(2, 'open', 'y'));
  assert.deepEqual(split(shown, 'Ready')[1], ['Waiting', ['x']]);
  placeCard(shown, 'y', 'Done');
  assert.deepEqual(split(shown, 'Ready')[0], ['Can start', ['x']]);
});

const column = (name, option_id) => ({ name, option_id, cards: [] });

const DEFAULT_TEMPLATE = { lanes: [], readiness: ['Done'] };

/** A session's folds for project P, seeded from `template`. */
function seeded(template = DEFAULT_TEMPLATE) {
  const store = new Map();
  seedFolds(store, 'P', template);
  return store;
}

test('isFolded_default_template_folds_nothing_in_lanes_and_only_done_in_readiness', () => {
  const folds = seeded().get('P');
  for (const each of [column('Backlog', 'b'), column('Done', 'd'), column('No status', null)]) {
    assert.equal(isFolded(folds, 'lanes', each), false, each.name);
  }
  assert.equal(isFolded(folds, 'readiness', column(' dOnE ', 'd')), true);
  for (const each of [column('Backlog', 'b'), column('Ready', 'r'), column('No status', null)]) {
    assert.equal(isFolded(folds, 'readiness', each), false, each.name);
  }
});

test('isFolded_with_no_entry_uses_the_built_in_template', () => {
  assert.deepEqual(BUILT_IN_TEMPLATE, DEFAULT_TEMPLATE);
  assert.equal(isFolded(undefined, 'readiness', column('Done', 'd')), true);
  assert.equal(isFolded(undefined, 'lanes', column('Done', 'd')), false);
});

test('startsFolded_backlog_matches_trimmed_and_in_any_case_and_no_other_lane', () => {
  assert.equal(startsFolded(['Backlog'], column('Backlog', 'b')), true);
  assert.equal(startsFolded(['Backlog'], column(' backlog ', 'b')), true);
  assert.equal(startsFolded([' BACKLOG '], column('Backlog', 'b')), true);
  for (const each of [column('Backlog 2', 'x'), column('Ready', 'r'), column('Done', 'd'), column('No status', null)]) {
    assert.equal(startsFolded(['Backlog'], each), false, each.name);
  }
});

test('isFolded_template_entry_for_a_lane_absent_from_the_board_folds_nothing', () => {
  const folds = seeded({ lanes: ['Backlog'], readiness: ['Backlog'] }).get('P');
  for (const each of [column('Todo', 't'), column('In progress', 'i'), column('Done', 'd'), column('No status', null)]) {
    assert.equal(isFolded(folds, 'lanes', each), false, each.name);
    assert.equal(isFolded(folds, 'readiness', each), false, each.name);
  }
});

test('isFolded_no_status_template_folds_the_apps_own_lane', () => {
  const folds = seeded({ lanes: ['No status'], readiness: [] }).get('P');
  assert.equal(isFolded(folds, 'lanes', column('No status', null)), true);
  assert.equal(isFolded(folds, 'lanes', column('Todo', 't')), false);
});

test('isFolded_no_status_template_folds_an_option_named_no_status_and_not_the_apps_renamed_lane', () => {
  const folds = seeded({ lanes: ['No status'], readiness: [] }).get('P');
  assert.equal(isFolded(folds, 'lanes', column('No status', 'ns')), true);
  assert.equal(isFolded(folds, 'lanes', column('Status not set', null)), false);
});

test('isFolded_a_toggled_lane_is_the_opposite_of_how_it_starts', () => {
  const store = seeded();
  toggleFold(store, 'P', 'lanes', 'b');
  toggleFold(store, 'P', 'readiness', 'd');
  toggleFold(store, 'P', 'lanes', '');
  assert.equal(isFolded(store.get('P'), 'lanes', column('Backlog', 'b')), true);
  assert.equal(isFolded(store.get('P'), 'readiness', column('Done', 'd')), false);
  assert.equal(isFolded(store.get('P'), 'lanes', column('No status', null)), true);
  toggleFold(store, 'P', 'lanes', 'b');
  assert.equal(isFolded(store.get('P'), 'lanes', column('Backlog', 'b')), false);
});

test('isFolded_two_lanes_with_one_name_both_start_folded_and_toggle_apart', () => {
  const store = seeded({ lanes: ['Todo'], readiness: [] });
  assert.equal(isFolded(store.get('P'), 'lanes', column('Todo', 'one')), true);
  assert.equal(isFolded(store.get('P'), 'lanes', column('Todo', 'two')), true);
  toggleFold(store, 'P', 'lanes', 'one');
  assert.equal(isFolded(store.get('P'), 'lanes', column('Todo', 'one')), false);
  assert.equal(isFolded(store.get('P'), 'lanes', column('Todo', 'two')), true);
});

test('seedFolds_on_a_key_already_seeded_keeps_the_entry_and_its_toggles', () => {
  const store = seeded({ lanes: ['Backlog'], readiness: ['Done'] });
  toggleFold(store, 'P', 'lanes', 'b');
  const before = store.get('P');

  seedFolds(store, 'P', { lanes: ['Todo'], readiness: [] });

  assert.equal(store.get('P'), before);
  assert.equal(isFolded(store.get('P'), 'lanes', column('Backlog', 'b')), false);
  assert.equal(isFolded(store.get('P'), 'lanes', column('Todo', 't')), false);
  assert.equal(isFolded(store.get('P'), 'readiness', column('Done', 'd')), true);
});

test('seedFolds_on_a_fresh_map_starts_from_the_template_again', () => {
  const first = seeded({ lanes: ['Backlog'], readiness: [] });
  toggleFold(first, 'P', 'lanes', 'b');

  const second = seeded({ lanes: ['Backlog'], readiness: [] });

  assert.equal(isFolded(second.get('P'), 'lanes', column('Backlog', 'b')), true);
});

test('seedFolds_keeps_a_copy_so_a_later_template_change_does_not_refold', () => {
  const template = { lanes: ['Backlog'], readiness: [] };
  const store = seeded(template);
  template.lanes.push('Todo');
  assert.equal(isFolded(store.get('P'), 'lanes', column('Todo', 't')), false);
});

test('toggleFold_in_one_mode_leaves_the_other_modes_folds', () => {
  const store = seeded();
  toggleFold(store, 'P', 'lanes', 'd');
  assert.equal(isFolded(store.get('P'), 'lanes', column('Done', 'd')), true);
  assert.equal(isFolded(store.get('P'), 'readiness', column('Done', 'd')), true);
  toggleFold(store, 'P', 'readiness', 'd');
  assert.equal(isFolded(store.get('P'), 'lanes', column('Done', 'd')), true);
  assert.equal(isFolded(store.get('P'), 'readiness', column('Done', 'd')), false);
});

test('isFolded_lane_added_to_the_board_after_seeding_follows_the_kept_template', () => {
  const store = seeded({ lanes: ['No status'], readiness: [] });
  // Seeded from a board with no lane of items with no status; that lane shows only once an item
  // loses its status.
  assert.equal(isFolded(store.get('P'), 'lanes', column('No status', null)), true);
});

/** Sets the issue number and labels of the card with `id`. */
function tag(value, id, number, ...labels) {
  const found = value.columns.flatMap((each) => each.cards).find((each) => each.item_id === id);
  found.number = number;
  found.labels = labels;
  return value;
}

const ids = (cards) => cards.map((each) => each.item_id);
const picks = (value) => upNext(value).map((pick) => pick.card.item_id);

test('upNext_lists_exactly_the_can_start_cards', () => {
  const shown = blockedBy(board({ Backlog: ['b'], Ready: ['free', 'held'], 'In progress': ['p'] }), 'held', link(5, 'open', 'p'));
  assert.deepEqual(picks(shown), ['free']);
});

test('upNext_ranks_high_first_then_most_unblocked_then_ready_order', () => {
  const shown = board({ Backlog: ['x', 'y'], Ready: ['a', 'b', 'c'] });
  tag(shown, 'x', 11);
  tag(shown, 'y', 12);
  tag(shown, 'c', 3, 'high');
  blockedBy(shown, 'x', link(2, 'open', 'b'));
  blockedBy(shown, 'y', link(2, 'open', 'b'));
  const ranked = upNext(shown);
  assert.deepEqual(
    ranked.map((pick) => pick.card.item_id),
    ['c', 'b', 'a'],
  );
  assert.deepEqual(ranked.map(pickReason), ['high', 'Unblocks 2 cards: #11, #12', 'Top of Ready']);
});

test('upNext_a_tie_on_unblocked_count_keeps_ready_order', () => {
  for (const order of [
    ['d', 'e'],
    ['e', 'd'],
  ]) {
    const shown = board({ Backlog: ['x', 'y'], Ready: ['a', ...order] });
    blockedBy(shown, 'x', link(4, 'open', 'd'));
    blockedBy(shown, 'y', link(5, 'open', 'e'));
    assert.deepEqual(picks(shown), [...order, 'a']);
  }
});

// A Ready card is never in a Done lane, so only a closed link clears it as a blocker.
test('upNext_counts_only_blockers_left', () => {
  const closed = blockedBy(board({ Backlog: ['x'], Ready: ['a'] }), 'x', link(1, 'closed', 'a'));
  assert.equal(pickReason(upNext(closed)[0]), 'Top of Ready');
});

test('pickReason_one_unblocked_card_is_singular', () => {
  const shown = tag(blockedBy(board({ Backlog: ['x'], Ready: ['a'] }), 'x', link(1, 'open', 'a')), 'x', 92);
  assert.equal(pickReason(upNext(shown)[0]), 'Unblocks 1 card: #92');
});

test('pickReason_a_card_with_no_number_is_named_by_its_title', () => {
  const shown = blockedBy(board({ Backlog: ['draft'], Ready: ['a'] }), 'draft', link(1, 'open', 'a'));
  assert.equal(pickReason(upNext(shown)[0]), 'Unblocks 1 card: draft');
});

test('upNext_matches_the_high_label_trimmed_in_any_case', () => {
  const shown = board({ Ready: ['a', 'b', 'c'] });
  tag(shown, 'b', 2, 'highlight');
  tag(shown, 'c', 3, ' High ');
  const ranked = upNext(shown);
  assert.deepEqual(
    ranked.map((pick) => pick.card.item_id),
    ['c', 'a', 'b'],
  );
  assert.deepEqual(
    ranked.map((pick) => pick.high),
    [true, false, false],
  );
});

test('couldBeReady_lists_backlog_cards_with_no_blocker_left_only', () => {
  const shown = board({ Backlog: ['free', 'cleared', 'held'], Ready: ['r'], 'In progress': ['p'] });
  blockedBy(shown, 'cleared', link(1, 'closed', 'p'));
  blockedBy(shown, 'held', link(2, 'open', 'p'));
  assert.deepEqual(ids(couldBeReady(shown)), ['free', 'cleared']);
});

test('upNext_a_done_card_blocked_by_a_ready_card_is_not_counted', () => {
  const shown = tag(blockedBy(board({ Ready: ['a', 'b'], Done: ['nine'] }), 'nine', link(2, 'open', 'b')), 'nine', 9);
  const ranked = upNext(shown);
  assert.deepEqual(
    ranked.map((pick) => pick.card.item_id),
    ['a', 'b'],
  );
  assert.deepEqual(ranked.map(pickReason), ['Top of Ready', 'Top of Ready']);
  assert.deepEqual(unblocks(shown, shown.columns[0].cards[1]), []);
});

test('unblocks_a_card_in_ready_backlog_or_in_progress_still_counts', () => {
  const shown = board({ Backlog: ['k'], Ready: ['b', 'r'], 'In progress': ['p'], Done: ['d'] });
  for (const id of ['r', 'k', 'p', 'd']) blockedBy(shown, id, link(2, 'open', 'b'));
  assert.deepEqual(ids(unblocks(shown, shown.columns[1].cards[0])), ['k', 'r', 'p']);
});

test('related_a_done_card_has_no_blockers_and_waits_on_nothing', () => {
  const shown = blockedBy(board({ Ready: ['a', 'b'], Done: ['nine'] }), 'nine', link(2, 'open', 'b'));
  assert.deepEqual(groups(related(shown, 'nine')), { blockers: [], waiting: [] });
  assert.deepEqual(groups(related(shown, 'b')), { blockers: [], waiting: [] });
});

test('notDone_board_with_no_done_lane_counts_every_card', () => {
  assert.equal(notDone(board({ Backlog: ['a', 'b'], Ready: ['c'], 'In progress': [] })), 3);
});

test('notDone_leaves_out_the_done_lane_matched_trimmed_in_any_case', () => {
  const shown = board({ Backlog: ['a', 'b'], Ready: ['c'], ' Done ': ['d', 'e', 'f'] });
  const others = shown.columns.filter((column) => column.name !== ' Done ').reduce((sum, column) => sum + column.cards.length, 0);
  assert.equal(notDone(shown), others);
  assert.equal(notDone(shown), 3);
});

test('notDone_board_with_every_card_in_done_is_zero', () => {
  assert.equal(notDone(board({ Ready: [], Done: ['a', 'b'] })), 0);
});

test('notDone_counts_an_option_named_no_status_and_the_apps_own_lane', () => {
  const shown = boardOf(['No status', 'opt', ['a', 'b']], ['Status not set', null, ['c']], ['Done', 'done', ['d']]);
  assert.equal(notDone(shown), 3);
});

test('notDone_drops_by_one_when_a_card_moves_to_done_and_rises_when_it_moves_back', () => {
  const shown = board({ Ready: ['a', 'b'], Done: ['c'] });
  assert.equal(notDone(shown), 2);
  placeCard(shown, 'a', 'Done');
  assert.equal(notDone(shown), 1);
  placeCard(shown, 'a', 'Ready');
  assert.equal(notDone(shown), 2);
});

const refusal = (itemId) => ({ itemId, title: itemId, error: { kind: 'forbidden', message: 'no' } });

test('dismissRefusal_drops_that_cards_line_and_keeps_the_others', () => {
  const store = new Map([['P', [refusal('a'), refusal('b'), refusal('c')]]]);
  dismissRefusal(store, 'P', 'b');
  assert.deepEqual(store.get('P').map((each) => each.itemId), ['a', 'c']);
  dismissRefusal(store, 'P', 'a');
  dismissRefusal(store, 'P', 'c');
  assert.equal(store.has('P'), false);
});

test('dismissRefusal_leaves_another_projects_lines', () => {
  const store = new Map([
    ['P', [refusal('a')]],
    ['Q', [refusal('a'), refusal('b')]],
  ]);
  dismissRefusal(store, 'P', 'a');
  assert.equal(store.has('P'), false);
  assert.deepEqual(store.get('Q').map((each) => each.itemId), ['a', 'b']);
});

test('dismissRefusal_of_a_card_with_no_line_changes_nothing', () => {
  const lines = [refusal('a')];
  const store = new Map([['P', lines]]);
  dismissRefusal(store, 'P', 'x');
  dismissRefusal(store, 'Q', 'a');
  assert.equal(store.get('P'), lines);
  assert.deepEqual([...store.keys()], ['P']);
});

test('statusLabel_names_the_lane_and_says_moving_during_a_move', () => {
  assert.equal(statusLabel('In review', false), 'Status: In review');
  assert.equal(statusLabel('In review', true), 'Status: In review, moving');
});

const STARTING_VIEW = { mode: 'lanes', upNextShown: true, doneShown: false, unlinkedHidden: false };

test('viewState_with_no_entry_is_lanes_with_up_next_on_done_hidden_and_unlinked_shown', () => {
  assert.deepEqual(viewState(new Map(), 'P'), STARTING_VIEW);
});

test('viewState_of_no_project_is_the_starting_state', () => {
  const store = new Map();
  setViewState(store, 'P', { mode: 'graph' });
  assert.deepEqual(viewState(store, null), STARTING_VIEW);
});

test('setViewState_keeps_the_values_it_does_not_change', () => {
  const store = new Map();
  setViewState(store, 'P', { mode: 'graph' });
  setViewState(store, 'P', { doneShown: true });
  setViewState(store, 'P', { unlinkedHidden: true });
  setViewState(store, 'P', { upNextShown: false });
  assert.deepEqual(viewState(store, 'P'), { mode: 'graph', upNextShown: false, doneShown: true, unlinkedHidden: true });
});

test('setViewState_on_one_project_leaves_another_project_as_it_starts', () => {
  const store = new Map();
  setViewState(store, 'P', { mode: 'readiness', upNextShown: false });
  assert.deepEqual(viewState(store, 'Q'), STARTING_VIEW);
});

test('viewState_on_a_fresh_map_starts_every_project_as_it_starts_today', () => {
  const before = new Map();
  setViewState(before, 'P', { mode: 'graph', upNextShown: false, doneShown: true, unlinkedHidden: true });
  assert.deepEqual(viewState(new Map(), 'P'), STARTING_VIEW);
});

test('setViewState_never_changes_the_starting_state', () => {
  setViewState(new Map(), 'P', { mode: 'graph', upNextShown: false, doneShown: true, unlinkedHidden: true });
  assert.deepEqual(INITIAL_VIEW, STARTING_VIEW);
});
