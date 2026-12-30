// PhotoSwipe 5 inside an element of the page. It brings the gestures (swipe, pinch, double tap,
// wheel, drag), but for the double click of a mouse; the keyboard, the buttons and the history stay with the application.

import PhotoSwipe from 'photoswipe';
import 'photoswipe/style.css';
import { useCallback, useEffect, useLayoutEffect, useRef } from 'react';
import type { MediaSummary } from '../../generated';
import type { LibrarySource } from '../library/source';
import {
  addFullSize,
  createSlideContent,
  needsFullSize,
  releaseSlideContent,
} from './slideContent';

interface PhotoSwipeOptions {
  stage: HTMLElement | null;
  index: number;
  totalCount: number;
  itemAt: (index: number) => MediaSummary | undefined;
  onIndexChange: (index: number) => void;
  /** The gesture that leaves: swiping down, or pinching out. */
  onClose: () => void;
  onTap: () => void;
  /** A click of a mouse that did not drag, which PhotoSwipe does not report on our images. */
  onClick: () => void;
  imageAddress: LibrarySource['imageAddress'];
}

const keyOf = (item: MediaSummary | undefined) =>
  item ? `${item.identifier} ${item.imageVersion}` : '';

export function usePhotoSwipe(options: PhotoSwipeOptions) {
  const { stage, index, totalCount, itemAt } = options;
  const latest = useRef(options);
  useLayoutEffect(() => {
    latest.current = options;
  });
  const instance = useRef<PhotoSwipe | null>(null);
  const shown = useRef(new Map<number, string>());
  const ready = totalCount > 0;

  useEffect(() => {
    if (!stage || !ready) return;
    const pswp = new PhotoSwipe({
      appendToEl: stage,
      index: latest.current.index,
      dataSource: [],
      loop: false,
      trapFocus: false,
      returnFocus: false,
      escKey: false,
      arrowKeys: false,
      arrowPrev: false,
      arrowNext: false,
      zoom: false,
      close: false,
      counter: false,
      preload: [2, 2],
      bgOpacity: 1,
      showHideAnimationType: 'none',
      bgClickAction: false,
      imageClickAction: false,
      tapAction: () => {
        latest.current.onTap();
      },
      doubleTapAction: 'zoom',
      wheelToZoom: true,
      secondaryZoomLevel: (levels) => Math.max(levels.fit * 2.5, Math.min(1, levels.fit * 4)),
      maxZoomLevel: (levels) => Math.max(2, levels.fit * 6),
      getViewportSizeFn: () => ({ x: stage.clientWidth || 1, y: stage.clientHeight || 1 }),
    });
    const remembered = shown.current;

    pswp.addFilter('numItems', () => latest.current.totalCount);
    pswp.addFilter('itemData', (_, position) => {
      const item = latest.current.itemAt(position);
      remembered.set(position, keyOf(item));
      return item
        ? { type: 'media', width: item.width, height: item.height, item }
        : { type: 'loading', width: 3, height: 2 };
    });
    pswp.on('contentLoad', (event) => {
      event.preventDefault();
      const item = event.content.data.item as MediaSummary | undefined;
      const element = item
        ? createSlideContent(item, latest.current.imageAddress)
        : document.createElement('div');
      event.content.element = element;
    });
    pswp.on('contentDestroy', (event) => {
      releaseSlideContent(event.content.element);
    });
    pswp.addFilter('useContentPlaceholder', () => false);
    pswp.addFilter('isContentZoomable', (_, content) => {
      const item = content.data.item as MediaSummary | undefined;
      return item?.mediaKind === 'photo';
    });

    // The application handles the keyboard.
    pswp.on('keydown', (event) => {
      event.preventDefault();
    });
    // PhotoSwipe assumes it covers the window; here it lies wherever the stage is.
    pswp.on('updateScrollOffset', () => {
      const box = stage.getBoundingClientRect();
      pswp.offset.x = box.left + window.scrollX;
      pswp.offset.y = box.top + window.scrollY;
    });

    let fullSizeTimer = 0;
    const considerFullSize = () => {
      window.clearTimeout(fullSizeTimer);
      // Only for the photo one stops at: each full size may have to be generated.
      fullSizeTimer = window.setTimeout(() => {
        const slide = pswp.currSlide;
        const item = slide?.data.item as MediaSummary | undefined;
        const element = slide?.content.element;
        if (
          slide &&
          item &&
          element &&
          needsFullSize(item, slide.currZoomLevel, window.devicePixelRatio)
        ) {
          addFullSize(element, item, latest.current.imageAddress);
        }
      }, 350);
    };
    pswp.on('change', () => {
      latest.current.onIndexChange(pswp.currIndex);
      considerFullSize();
    });
    pswp.on('zoomPanUpdate', considerFullSize);
    pswp.on('resize', considerFullSize);

    // Closing is a request to the application, which then removes the viewer.
    const close = pswp.close.bind(pswp);
    pswp.close = () => {
      latest.current.onClose();
    };

    pswp.init();
    // Inside the page it is not a dialog.
    pswp.element?.setAttribute('role', 'presentation');
    instance.current = pswp;

    let pointer = '';
    let pressedAt = { x: 0, y: 0 };
    const refreshOffset = (event: PointerEvent) => {
      pointer = event.pointerType;
      pressedAt = { x: event.clientX, y: event.clientY };
      pswp.setScrollOffset(0, 0);
    };
    stage.addEventListener('pointerdown', refreshOffset, true);
    // PhotoSwipe only takes clicks on images of its own. A finger's double tap is its business.
    const zoomThere = (event: MouseEvent) => {
      if (pointer !== 'mouse') return;
      pswp.currSlide?.toggleZoom({
        x: event.pageX - pswp.offset.x,
        y: event.pageY - pswp.offset.y,
      });
    };
    stage.addEventListener('dblclick', zoomThere);
    const clicked = (event: MouseEvent) => {
      const moved = Math.hypot(event.clientX - pressedAt.x, event.clientY - pressedAt.y);
      if (pointer === 'mouse' && moved < 10) latest.current.onClick();
    };
    stage.addEventListener('click', clicked);
    // Nothing scrolls here, yet Chromium may count a quick swipe as momentum, and then takes the next
    // tap, wherever it lands, as the one that stops it. A movement we consume leaves no momentum.
    const consumeMovement = (event: TouchEvent) => {
      if (event.cancelable) event.preventDefault();
    };
    stage.addEventListener('touchmove', consumeMovement, { passive: false });
    const observer =
      typeof ResizeObserver === 'undefined'
        ? null
        : new ResizeObserver(() => {
            pswp.updateSize(true);
          });
    observer?.observe(stage);

    return () => {
      window.clearTimeout(fullSizeTimer);
      observer?.disconnect();
      stage.removeEventListener('pointerdown', refreshOffset, true);
      stage.removeEventListener('dblclick', zoomThere);
      stage.removeEventListener('click', clicked);
      stage.removeEventListener('touchmove', consumeMovement);
      instance.current = null;
      remembered.clear();
      const element = pswp.element;
      pswp.close = close;
      pswp.destroy();
      element?.remove();
    };
  }, [stage, ready]);

  useEffect(() => {
    const pswp = instance.current;
    if (pswp && pswp.currIndex !== index) pswp.goTo(index);
  }, [index]);

  // Months that arrive, or a timeline that changed, replace what the slides show.
  useEffect(() => {
    const pswp = instance.current;
    if (!pswp) return;
    for (let position = index - 2; position <= index + 2; position += 1) {
      const remembered = shown.current.get(position);
      if (remembered !== undefined && remembered !== keyOf(itemAt(position))) {
        pswp.refreshSlideContent(position);
      }
    }
  });

  const toggleZoom = useCallback(() => {
    instance.current?.toggleZoom();
  }, []);
  return { toggleZoom };
}
