// The secret of a share link arrives in the fragment of its address, which no server sees. It is
// taken out of the address before anything else runs, so that it is neither kept in the history
// nor copied along.

export function takeSecret(
  location: Pick<Location, 'hash' | 'pathname' | 'search'>,
  history: Pick<History, 'replaceState' | 'state'>,
): string | null {
  const secret = location.hash.slice(1);
  if (location.hash) {
    history.replaceState(history.state, '', `${location.pathname}${location.search}`);
  }
  return secret || null;
}

/** The share link named by the path of the page, "/share/{identifier}". */
export function shareLinkOf(pathname: string): string | null {
  return /^\/share\/([^/]+)\/?$/.exec(pathname)?.[1] ?? null;
}
