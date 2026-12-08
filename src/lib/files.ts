// The Files view's link rules that need no Svelte, so `npm test` can import them. No value imports.

/** The repository and branch the Files view shows. */
export interface OnScreen {
  owner: string;
  name: string;
  branch: string;
}

/** The path a GitHub address names in the repository and branch on screen, `''` for the root, or
 *  null for any other address. The owner and repository are compared ignoring case, as GitHub
 *  does, and the branch exactly. `new URL` resolves `..` and `%2e%2e` before the path is read, so
 *  an address that climbs into another repository is not taken for this one. */
export function repoPath(href: string, on: OnScreen): string | null {
  let url: URL;
  try {
    url = new URL(href);
  } catch {
    return null;
  }
  if (url.origin !== 'https://github.com') return null;
  const segments = decoded(url.pathname.split('/').slice(1));
  if (segments === null) return null;
  const branch = on.branch.split('/');
  const [owner, name, kind] = segments;
  if (
    segments.length < 3 + branch.length ||
    owner.toLowerCase() !== on.owner.toLowerCase() ||
    name.toLowerCase() !== on.name.toLowerCase() ||
    (kind !== 'blob' && kind !== 'tree') ||
    branch.some((part, i) => segments[3 + i] !== part)
  ) {
    return null;
  }
  const rest = segments.slice(3 + branch.length).filter((segment) => segment !== '');
  // A decoded `/` would name a different path from the one the address shows.
  if (rest.some((segment) => segment.includes('/'))) return null;
  return rest.join('/');
}

/** The id core gives the heading a `#` link names, or null for any other link. Core's ids are
 *  lowercase, so the fragment is lowercased to match. */
export function headingId(href: string): string | null {
  if (!href.startsWith('#') || href === '#') return null;
  const segment = decoded([href.slice(1)]);
  return segment === null ? null : `user-content-${segment[0].toLowerCase()}`;
}

function decoded(segments: string[]): string[] | null {
  try {
    return segments.map(decodeURIComponent);
  } catch {
    return null;
  }
}
