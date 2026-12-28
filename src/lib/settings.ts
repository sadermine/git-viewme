// Pure rules of the Settings page. Like refresh.ts, it imports types only, so `npm test` runs it
// under Node directly.
import type { CardLayout, Preferences } from './types';

/** The interval's bounds, as `RefreshMinutes` in crates/core/src/settings.rs enforces them. */
export const MIN_MINUTES = 1;
export const MAX_MINUTES = 1440;

export type ParsedMinutes = { ok: true; minutes: number } | { ok: false; message: string };

/** Reads the interval field: a whole number of minutes from 1 to 1440. */
export function parseMinutes(raw: string): ParsedMinutes {
  const text = raw.trim();
  const refused = { ok: false, message: `Enter a whole number of minutes from ${MIN_MINUTES} to ${MAX_MINUTES}.` } as const;
  if (!/^\d+$/.test(text)) return refused;
  const minutes = Number(text);
  return minutes >= MIN_MINUTES && minutes <= MAX_MINUTES ? { ok: true, minutes } : refused;
}

/** Reads a lane-name field: one name per line, trimmed, with empty lines and a repeat of a name in
 *  any case dropped. One per line rather than comma separated, because a lane name can hold a
 *  comma. */
export function parseLaneNames(raw: string): string[] {
  const names: string[] = [];
  for (const line of raw.split('\n')) {
    const name = line.trim();
    if (name !== '' && !names.some((each) => each.toLowerCase() === name.toLowerCase())) names.push(name);
  }
  return names;
}

export type ParsedSites = { ok: true; sites: string[] } | { ok: false; message: string };

/** A host name of letters, digits and hyphens in dot-separated labels, with an optional leading
 *  `*.`, as `ApprovedSite` in crates/core/src/settings.rs accepts it. */
const SITE = /^(\*\.)?[a-z0-9-]+(\.[a-z0-9-]+)*$/;
const MAX_HOST = 253;

/** Reads the approved-sites field: one entry per line, trimmed and lowercased, with blank lines and
 *  repeats dropped. Refuses the first line that is not a host name, as core would. */
export function parseSites(raw: string): ParsedSites {
  const sites: string[] = [];
  for (const line of raw.split('\n')) {
    const site = line.trim().toLowerCase();
    if (site === '') continue;
    if (!SITE.test(site) || site.replace(/^\*\./, '').length > MAX_HOST) {
      return {
        ok: false,
        message: `"${line.trim()}" is not a site. Enter a host name such as docs.rs, or *. and a host name such as *.example.com: letters, digits, hyphens and dots, with no scheme or path.`,
      };
    }
    if (!sites.includes(site)) sites.push(site);
  }
  return { ok: true, sites };
}

/** The automatic refresh interval in milliseconds, or `null` when it is off or the settings have
 *  not loaded, so nothing refreshes on its own until they have. */
export function refreshAfter(preferences: Preferences | null): number | null {
  if (preferences === null || !preferences.auto_refresh) return null;
  return preferences.auto_refresh_minutes * 60_000;
}

/** Whether long lines in the Files view and in a card's code blocks wrap. Until the settings have
 *  loaded, or when they cannot be read, they wrap, as core's default does, so a file opened before
 *  the settings load does not jump from scrolling to wrapped. */
export function wordWrap(preferences: Preferences | null): boolean {
  return preferences?.word_wrap ?? true;
}

/** A part of a Project card: `open` is the button that holds its number and title and opens the card
 *  reader, `control` is Move to, or the lane name in the Graph, and `labels` its labels. */
export type CardPart = 'open' | 'control' | 'labels';

/** A card's columns in every mode, left to right, each listing its parts top to bottom. The card
 *  renders them in this order, so the keyboard order is the order on screen; nothing reorders them
 *  with CSS. A stacked card has one column, and its control sits on the number's row. */
export function cardColumns(layout: CardLayout): CardPart[][] {
  switch (layout) {
    case 'stacked':
      return [['open', 'control', 'labels']];
    case 'title_left':
      return [['open'], ['control', 'labels']];
    case 'title_right':
      return [['control', 'labels'], ['open']];
  }
}
