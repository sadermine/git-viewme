import assert from 'node:assert/strict';
import { test } from 'node:test';
import { opensOnGitHub, otherFields, statusOf } from '../src/lib/reader.ts';

test('opensOnGitHub_a_github_page_opens', () => {
  assert.equal(opensOnGitHub('https://github.com/sadermine/git-viewme/issues/6'), true);
});

test('opensOnGitHub_any_other_address_does_not_open', () => {
  for (const href of [
    'http://github.com/o/r',
    'https://github.com.example.com/o/r',
    'https://example.com/https://github.com/',
    'https://gist.github.com/o/1',
    'javascript:alert(1)',
    '/o/r/issues/6',
    '#heading',
    '',
  ]) {
    assert.equal(opensOnGitHub(href), false, href);
  }
});

test('statusOf_reads_the_status_field_and_otherFields_leaves_it_out', () => {
  const fields = [
    { name: 'Estimate', value: '3' },
    { name: 'Status', value: 'In progress' },
    { name: 'QA', value: 'Per card' },
  ];
  assert.equal(statusOf(fields), 'In progress');
  assert.deepEqual(otherFields(fields), [
    { name: 'Estimate', value: '3' },
    { name: 'QA', value: 'Per card' },
  ]);
});

test('statusOf_an_item_with_no_status_is_null', () => {
  assert.equal(statusOf([{ name: 'QA', value: 'Per card' }]), null);
  assert.equal(statusOf([]), null);
});
