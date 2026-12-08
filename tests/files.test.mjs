import assert from 'node:assert/strict';
import { test } from 'node:test';
import { headingId, repoPath } from '../src/lib/files.ts';

const on = { owner: 'o', name: 'r', branch: 'main' };

test('repoPath_an_address_in_the_repository_and_branch_on_screen_is_its_path', () => {
  assert.equal(repoPath('https://github.com/o/r/blob/main/docs/setup.md', on), 'docs/setup.md');
  assert.equal(repoPath('https://github.com/o/r/tree/main/docs', on), 'docs');
  assert.equal(repoPath('https://github.com/o/r/tree/main', on), '');
  assert.equal(repoPath('https://github.com/O/R/blob/main/a%20b.md', on), 'a b.md');
  assert.equal(repoPath('https://github.com/o/r/blob/feature/x/a.md', { ...on, branch: 'feature/x' }), 'a.md');
  assert.equal(repoPath('https://github.com/o/r/blob/main/docs/setup.md#usage', on), 'docs/setup.md');
});

test('repoPath_any_other_address_is_null', () => {
  for (const href of [
    'https://github.com/o/other/blob/main/a.md',
    'https://github.com/x/r/blob/main/a.md',
    'https://github.com/o/r/blob/dev/a.md',
    'https://github.com/o/r/blob/main2/a.md',
    'https://github.com/o/r/issues/6',
    'http://github.com/o/r/blob/main/a.md',
    'https://github.com.example.com/o/r/blob/main/a.md',
    '#install',
    'setup.md',
    'javascript:alert(1)',
    '',
    'https://github.com/o/r/blob/main/../../../x/y/blob/main/a.md',
    'https://github.com/o/r/blob/main/a%ZZ.md',
  ]) {
    assert.equal(repoPath(href, on), null, href);
  }
});

test('headingId_a_fragment_is_its_user_content_id', () => {
  assert.equal(headingId('#install'), 'user-content-install');
  assert.equal(headingId('#Install'), 'user-content-install');
  assert.equal(headingId('#caf%C3%A9'), 'user-content-café');
  assert.equal(headingId('https://github.com/o/r'), null);
  assert.equal(headingId('setup.md#x'), null);
  assert.equal(headingId('#%ZZ'), null);
  // An empty fragment names no heading, not the empty slug a heading of only emoji or punctuation gets.
  assert.equal(headingId('#'), null);
});
