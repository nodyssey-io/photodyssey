// What one slide of the viewer shows: the placeholder, the thumbnail at once, the preview over
// them, and the full size only when the screen or the zoom calls for it. Images are displayed as
// they are served, never drawn into a canvas, which would lose their high dynamic range.

import type { MediaSummary } from '../../generated';
import type { LibrarySource } from '../library/source';
import { placeholderImage } from '../library/thumbHash';
import styles from './Viewer.module.css';

/** Longest side of the preview the server generates. */
export const PREVIEW_SIDE = 1920;

/** Whether showing the item at this zoom asks for more pixels than the preview has. */
export function needsFullSize(
  item: Pick<MediaSummary, 'mediaKind' | 'width' | 'height'>,
  zoomLevel: number,
  pixelRatio: number,
): boolean {
  const longest = Math.max(item.width, item.height);
  if (item.mediaKind !== 'photo' || longest <= PREVIEW_SIDE) return false;
  // A small shortfall is not worth generating an image for.
  return zoomLevel * longest * pixelRatio > PREVIEW_SIDE * 1.1;
}

function layer(address: string, className: string | undefined): HTMLImageElement {
  const image = document.createElement('img');
  image.alt = '';
  image.decoding = 'async';
  image.draggable = false;
  image.className = className ?? '';
  image.addEventListener('load', () => {
    image.dataset.loaded = 'true';
  });
  image.src = address;
  return image;
}

export function createSlideContent(
  item: MediaSummary,
  imageAddress: LibrarySource['imageAddress'],
): HTMLDivElement {
  const element = document.createElement('div');
  element.className = styles.media ?? '';
  element.dataset.identifier = item.identifier;
  const placeholder = placeholderImage(item.placeholder);
  if (placeholder) element.style.backgroundImage = `url("${placeholder}")`;
  const thumbnail = layer(imageAddress(item, 'thumbnail'), styles.layer);
  thumbnail.dataset.size = 'thumbnail';
  const preview = layer(imageAddress(item, 'preview'), styles.layer);
  preview.dataset.size = 'preview';
  // The placeholder behind would show through the edges of a sharp image.
  preview.addEventListener('load', () => {
    element.style.backgroundImage = '';
  });
  element.append(thumbnail, preview);
  return element;
}

export function addFullSize(
  element: HTMLElement,
  item: MediaSummary,
  imageAddress: LibrarySource['imageAddress'],
): void {
  if (element.querySelector('[data-size="full"]')) return;
  const full = layer(imageAddress(item, 'full'), styles.layer);
  full.dataset.size = 'full';
  element.append(full);
}

/** Removing the addresses cancels the requests still under way. */
export function releaseSlideContent(element: Element | undefined): void {
  element?.querySelectorAll('img').forEach((image) => {
    if (!image.dataset.loaded) image.removeAttribute('src');
  });
}
