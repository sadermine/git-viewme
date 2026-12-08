import assert from 'node:assert/strict';
import { test } from 'node:test';
import { linkAction, otherFields, siteOf, statusOf } from '../src/lib/reader.ts';

const CHOICES = ['nothing', 'ask', 'open'];
const prefs = (approved_sites, external_links) => ({ approved_sites, external_links });

test('linkAction_an_approved_host_opens_at_once_and_a_subdomain_follows_the_choice', () => {
  for (const choice of CHOICES) {
    assert.equal(linkAction('https://github.com/o/r', prefs(['github.com'], choice)), 'open', choice);
    assert.equal(linkAction('https://gist.github.com/o/1', prefs(['github.com'], choice)), choice);
  }
});

test('linkAction_with_no_approved_sites_github_follows_the_choice', () => {
  for (const choice of CHOICES) {
    assert.equal(linkAction('https://github.com/o/r', prefs([], choice)), choice);
  }
});

test('linkAction_a_wildcard_approves_subdomains_but_not_the_name_itself', () => {
  for (const choice of CHOICES) {
    assert.equal(linkAction('https://docs.example.com/a', prefs(['*.example.com'], choice)), 'open', choice);
    assert.equal(linkAction('https://example.com/a', prefs(['*.example.com'], choice)), choice);
  }
});

test('linkAction_http_follows_the_choice_even_when_the_host_is_approved', () => {
  for (const choice of CHOICES) {
    assert.equal(linkAction('http://github.com/o/r', prefs(['github.com'], choice)), choice);
  }
});

test('linkAction_a_lookalike_address_follows_the_choice', () => {
  for (const href of [
    'https://github.com.evil.example/x',
    'https://evil.example/https://github.com/',
    'https://github.com@evil.example/',
  ]) {
    for (const choice of CHOICES) {
      assert.equal(linkAction(href, prefs(['github.com'], choice)), choice, `${href} ${choice}`);
    }
  }
});

test('linkAction_an_unapproved_site_does_what_the_choice_says', () => {
  const href = 'https://docs.rs/serde';
  assert.equal(linkAction(href, prefs(['github.com'], 'nothing')), 'nothing');
  assert.equal(linkAction(href, prefs(['github.com'], 'ask')), 'ask');
  assert.equal(linkAction(href, prefs(['github.com'], 'open')), 'open');
});

test('linkAction_a_link_that_is_not_a_web_address_does_nothing_under_every_choice_and_list', () => {
  for (const href of ['javascript:alert(1)', 'file:///C:/x', 'mailto:a@b.c', '/o/r/issues/6', '#heading', '']) {
    for (const sites of [['github.com'], [], ['*.example.com']]) {
      for (const choice of CHOICES) {
        assert.equal(linkAction(href, prefs(sites, choice)), 'nothing', `${href} ${choice}`);
      }
    }
  }
});

test('linkAction_before_the_settings_load_does_nothing', () => {
  assert.equal(linkAction('https://github.com/o/r', null), 'nothing');
});

test('siteOf_gives_the_host_of_an_https_link_or_null', () => {
  assert.equal(siteOf('https://Docs.RS:8443/serde'), 'docs.rs');
  assert.equal(siteOf('/o/r'), null);
});

test('siteOf_an_http_link_is_null_so_the_dialog_offers_no_checkbox', () => {
  assert.equal(siteOf('http://docs.rs/serde'), null);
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
