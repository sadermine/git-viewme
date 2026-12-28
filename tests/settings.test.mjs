import assert from 'node:assert/strict';
import { test } from 'node:test';
import { cardColumns, parseLaneNames, parseMinutes, parseSites, refreshAfter, wordWrap } from '../src/lib/settings.ts';

const MINUTE = 60_000;

test('parseSites_one_entry_per_line_is_trimmed_lowercased_with_blanks_and_repeats_dropped', () => {
  assert.deepEqual(parseSites(' Docs.RS \r\n\n*.example.com\ndocs.rs\n'), { ok: true, sites: ['docs.rs', '*.example.com'] });
  assert.deepEqual(parseSites(''), { ok: true, sites: [] });
});

test('parseSites_refuses_the_first_line_that_is_not_a_host_name', () => {
  for (const line of ['https://docs.rs', 'docs.rs/x', '*', 'a b', '.rs', 'docs..rs', 'docs.rs.', 'a.*.com', `${'a.'.repeat(126)}com`]) {
    const parsed = parseSites(`github.com\n${line}`);
    assert.equal(parsed.ok, false, `${JSON.stringify(line)} was accepted`);
    assert.match(parsed.message, /is not a site/);
  }
});

test('parseLaneNames_one_name_per_line_is_trimmed_with_empty_lines_dropped', () => {
  assert.deepEqual(parseLaneNames(' Backlog \r\n\n  \nIn progress, review\n'), ['Backlog', 'In progress, review']);
  assert.deepEqual(parseLaneNames(''), []);
});

test('parseLaneNames_a_repeat_in_any_case_is_dropped_and_the_first_kept', () => {
  assert.deepEqual(parseLaneNames('Done\n done \nDONE\nTodo'), ['Done', 'Todo']);
});

test('the interval field accepts whole minutes from 1 to 1440', () => {
  assert.deepEqual(parseMinutes('1'), { ok: true, minutes: 1 });
  assert.deepEqual(parseMinutes('1440'), { ok: true, minutes: 1440 });
  assert.deepEqual(parseMinutes(' 12 '), { ok: true, minutes: 12 });
});

test('the interval field refuses zero, negatives, text, decimals, nothing and more than a day', () => {
  for (const raw of ['0', '-3', 'abc', '1.5', '', '   ', '1441', '1e2', '+5']) {
    const parsed = parseMinutes(raw);
    assert.equal(parsed.ok, false, `${JSON.stringify(raw)} was accepted`);
    assert.match(parsed.message, /1 to 1440/);
  }
});

test('automatic refresh waits the chosen minutes', () => {
  assert.equal(refreshAfter({ card_layout: 'stacked', auto_refresh: true, auto_refresh_minutes: 1, start_folded_lanes: [], start_folded_readiness: [] }), MINUTE);
  assert.equal(refreshAfter({ card_layout: 'stacked', auto_refresh: true, auto_refresh_minutes: 5, start_folded_lanes: [], start_folded_readiness: [] }), 5 * MINUTE);
});

test('automatic refresh is off when unticked, and before the settings load', () => {
  assert.equal(refreshAfter({ card_layout: 'stacked', auto_refresh: false, auto_refresh_minutes: 5, start_folded_lanes: [], start_folded_readiness: [] }), null);
  assert.equal(refreshAfter(null), null);
});

test('the longest interval stays inside what a timer can wait', () => {
  assert.ok(refreshAfter({ card_layout: 'stacked', auto_refresh: true, auto_refresh_minutes: 1440, start_folded_lanes: [], start_folded_readiness: [] }) <= 2 ** 31 - 1);
});

const withWrap = (word_wrap) => ({
  card_layout: 'stacked',
  auto_refresh: true,
  auto_refresh_minutes: 5,
  start_folded_lanes: [],
  start_folded_readiness: [],
  word_wrap,
});

test('long lines wrap when word wrap is ticked', () => {
  assert.equal(wordWrap(withWrap(true)), true);
});

test('long lines scroll sideways when word wrap is unticked', () => {
  assert.equal(wordWrap(withWrap(false)), false);
});

test('long lines wrap before the settings load, as the default does', () => {
  assert.equal(wordWrap(null), true);
});

/** The focusable parts of a card in document order, which is the keyboard order. */
const keyboardOrder = (layout) => cardColumns(layout).flat().filter((part) => part !== 'labels');

test('a stacked card is one column, the open button, the control, then the labels', () => {
  assert.deepEqual(cardColumns('stacked'), [['open', 'control', 'labels']]);
  assert.deepEqual(keyboardOrder('stacked'), ['open', 'control']);
});

test('title left puts the open button in the left column and the control then the labels in the right', () => {
  assert.deepEqual(cardColumns('title_left'), [['open'], ['control', 'labels']]);
  assert.deepEqual(keyboardOrder('title_left'), ['open', 'control']);
});

test('title right puts the control then the labels in the left column, so the control comes first', () => {
  assert.deepEqual(cardColumns('title_right'), [['control', 'labels'], ['open']]);
  assert.deepEqual(keyboardOrder('title_right'), ['control', 'open']);
});
