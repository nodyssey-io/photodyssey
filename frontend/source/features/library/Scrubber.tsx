import { useRef } from 'react';
import { useIntl } from 'react-intl';
import styles from './Scrubber.module.css';

interface ScrubberProps {
  /** Position in the grid, from 0 to 1. */
  fraction: number;
  /** Shown while the grid moves. */
  visible: boolean;
  /** The month and year at this position. */
  label: string;
  onScrub: (fraction: number) => void;
  onEnd: () => void;
}

/** The handle on the side of a phone screen that travels through the dates. */
export function Scrubber({ fraction, visible, label, onScrub, onEnd }: ScrubberProps) {
  const intl = useIntl();
  const track = useRef<HTMLDivElement>(null);
  const dragging = useRef(false);
  const bounded = Math.min(1, Math.max(0, fraction));

  const scrubTo = (clientY: number) => {
    const box = track.current?.getBoundingClientRect();
    if (!box || box.height === 0) return;
    onScrub(Math.min(1, Math.max(0, (clientY - box.top) / box.height)));
  };
  const stop = () => {
    if (!dragging.current) return;
    dragging.current = false;
    onEnd();
  };

  return (
    <div ref={track} className={styles.track}>
      <div
        role="slider"
        tabIndex={0}
        aria-orientation="vertical"
        aria-label={intl.formatMessage({ id: 'library.scrubber' })}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={Math.round(bounded * 100)}
        aria-valuetext={label}
        className={`${styles.thumb ?? ''} ${visible ? (styles.visible ?? '') : ''}`}
        style={{ top: `${String(bounded * 100)}%` }}
        onPointerDown={(event) => {
          dragging.current = true;
          event.currentTarget.setPointerCapture(event.pointerId);
        }}
        onPointerMove={(event) => {
          if (dragging.current) scrubTo(event.clientY);
        }}
        onPointerUp={stop}
        onPointerCancel={stop}
        onKeyDown={(event) => {
          const step = event.key === 'ArrowDown' ? 0.02 : event.key === 'ArrowUp' ? -0.02 : 0;
          if (step === 0) return;
          event.preventDefault();
          onScrub(Math.min(1, Math.max(0, bounded + step)));
        }}
      >
        <span className={styles.label}>{label}</span>
      </div>
    </div>
  );
}
