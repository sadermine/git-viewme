// The card reader's rules that need no Svelte, so `npm test` can import them. Type imports only.
import type { CardField, Preferences } from './types';

/** The field whose value is a card's lane. */
const STATUS = 'Status';

/** What a click on a link in rendered Markdown does. */
export type LinkAction = 'open' | 'ask' | 'nothing';

/** The whole rule for a link in rendered Markdown, the only gate before the system browser, since
 *  the opener allows every `http` and `https` address. Only `http` and `https` links can open. An
 *  `https` link whose host is an approved site, exactly or under a `*.` entry, opens at once; any
 *  other web link follows the user's choice. Until the settings have loaded, a link does nothing. */
export function linkAction(
  href: string,
  preferences: Pick<Preferences, 'external_links' | 'approved_sites'> | null,
): LinkAction {
  if (preferences === null) return 'nothing';
  let url: URL;
  try {
    url = new URL(href);
  } catch {
    return 'nothing';
  }
  if (url.protocol !== 'http:' && url.protocol !== 'https:') return 'nothing';
  const host = url.hostname;
  const approved = preferences.approved_sites.some((site) =>
    site.startsWith('*.') ? host.endsWith(site.slice(1)) : host === site,
  );
  if (url.protocol === 'https:' && approved) return 'open';
  return preferences.external_links;
}

/** The host an `https` link goes to, as `linkAction` reads it, or null for any other link, since
 *  approving a site opens only its `https` links at once. */
export function siteOf(href: string): string | null {
  try {
    const url = new URL(href);
    return url.protocol === 'https:' ? url.hostname : null;
  } catch {
    return null;
  }
}

/** The card's Status, or null when the item has none. */
export function statusOf(fields: readonly CardField[]): string | null {
  return fields.find((field) => field.name === STATUS)?.value ?? null;
}

/** Every field but Status, in GitHub's order, since the reader shows Status first. */
export function otherFields(fields: readonly CardField[]): CardField[] {
  return fields.filter((field) => field.name !== STATUS);
}
