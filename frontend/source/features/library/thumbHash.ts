import { thumbHashToDataURL } from 'thumbhash';

const MAXIMUM_CACHED = 2000;
const cache = new Map<string, string | null>();

/** The tiny image encoded in a placeholder, as a data address; null when it cannot be read. */
export function placeholderImage(placeholder: string | null): string | null {
  if (!placeholder) return null;
  const cached = cache.get(placeholder);
  if (cached !== undefined) return cached;
  let image: string | null = null;
  try {
    const bytes = Uint8Array.from(window.atob(placeholder), (character) => character.charCodeAt(0));
    if (bytes.length >= 5) image = thumbHashToDataURL(bytes);
  } catch {
    // A damaged placeholder only costs the preview.
  }
  if (cache.size >= MAXIMUM_CACHED) cache.delete(cache.keys().next().value ?? '');
  cache.set(placeholder, image);
  return image;
}
