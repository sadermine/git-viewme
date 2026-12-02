import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const css = readFileSync(new URL('../src/app.css', import.meta.url), 'utf8');

/** The custom properties set in the first `:root { ... }` after `from`. */
function tokens(from) {
  const start = css.indexOf(':root {', css.indexOf(from));
  const body = css.slice(start, css.indexOf('}', start));
  return Object.fromEntries([...body.matchAll(/(--[\w-]+):\s*([^;]+?)\s*;/g)].map((m) => [m[1], m[2]]));
}

const THEMES = { light: tokens(''), dark: tokens('@media (prefers-color-scheme: dark)') };
const TEXT = ['--text', '--text-muted', '--accent', '--danger', '--ok', '--warn'];

function luminance(hex) {
  assert.match(hex, /^#[0-9a-fA-F]{6}$/, `${hex} is not a six-digit hex color`);
  const [r, g, b] = [1, 3, 5].map((at) => {
    const c = parseInt(hex.slice(at, at + 2), 16) / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrast(a, b) {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

test('both themes define the same color tokens', () => {
  assert.deepEqual(Object.keys(THEMES.dark).sort(), Object.keys(THEMES.light).sort());
});

for (const [theme, set] of Object.entries(THEMES)) {
  test(`every ${theme} text token keeps 4.5:1 against every ${theme} background token`, () => {
    const backgrounds = Object.keys(set).filter((name) => name.startsWith('--bg'));
    assert.ok(backgrounds.length > 0);
    const failing = [];
    for (const text of TEXT) {
      assert.ok(set[text], `${text} is missing from the ${theme} theme`);
      for (const bg of backgrounds) {
        const ratio = contrast(set[text], set[bg]);
        if (ratio < 4.5) failing.push(`${text} on ${bg}: ${ratio.toFixed(2)}:1`);
      }
    }
    assert.deepEqual(failing, []);
  });

  test(`${theme} --on-fill keeps 4.5:1 against --fill`, () => {
    assert.ok(contrast(set['--on-fill'], set['--fill']) >= 4.5);
  });
}
