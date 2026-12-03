// The card reader's rules that need no Svelte, so `npm test` can import them. Type imports only.
import type { CardField } from './types';

/** The field whose value is a card's lane. */
const STATUS = 'Status';

/** Whether a link in a card's body or comments opens, in the system browser. The opener allows
 *  GitHub alone, so every other link does nothing when clicked. */
export function opensOnGitHub(href: string): boolean {
  return href.startsWith('https://github.com/');
}

/** The card's Status, or null when the item has none. */
export function statusOf(fields: readonly CardField[]): string | null {
  return fields.find((field) => field.name === STATUS)?.value ?? null;
}

/** Every field but Status, in GitHub's order, since the reader shows Status first. */
export function otherFields(fields: readonly CardField[]): CardField[] {
  return fields.filter((field) => field.name !== STATUS);
}
