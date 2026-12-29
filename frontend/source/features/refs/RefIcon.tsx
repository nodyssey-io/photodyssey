// The signs of the ref types, drawn here: decorative, the name of the type says it too.

import type { ReactNode } from 'react';
import styles from './RefIcon.module.css';

const SHAPES: Record<string, ReactNode> = {
  album: <path d="M4 5h16v14H4zM4 15l5-5 4 4 2-2 5 5" />,
  country: <path d="M5 21V4M5 5h13l-3 4 3 4H5" />,
  region: <path d="M3 6l6-2 6 2 6-2v14l-6 2-6-2-6 2zM9 4v14M15 6v14" />,
  city: <path d="M3 21h18M5 21V9h6v12M11 21V4h8v17M14 8h2M14 12h2M14 16h2M8 13v.1M8 17v.1" />,
  place: (
    <path d="M12 21s-6-5.5-6-11a6 6 0 0 1 12 0c0 5.500-6 11-6 11zM12 12a2 2 0 1 0 0-4 2 2 0 0 0 0 4" />
  ),
  person: <path d="M12 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM4 21c0-4.500 3.500-7 8-7s8 2.500 8 7" />,
  animal: (
    <path d="M12 13c-3 0-5 3-5 5 0 3 3 1.500 5 1.500s5 1.500 5-1.500c0-2-2-5-5-5zM6 11v.1M9 6v.1M15 6v.1M18 11v.1" />
  ),
  event: <path d="M4 6h16v14H4zM4 10h16M8 3v5M16 3v5" />,
  activity: <path d="M3 13h4l3-8 4 15 3-7h4" />,
  camera: <path d="M3 8h4l2-3h6l2 3h4v11H3zM12 17a3.500 3.500 0 1 0 0-7 3.500 3.500 0 0 0 0 7" />,
  lens: <path d="M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 16a4 4 0 1 0 0-8 4 4 0 0 0 0 8" />,
  photographer: (
    <path d="M9 9a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM3 20c0-4 2.500-6 6-6 1.500 0 2.500.3 3.500 1M13 13h8v7h-8zM17 18a1.500 1.500 0 1 0 0-3 1.500 1.500 0 0 0 0 3" />
  ),
  keyword: <path d="M9 4L7 20M17 4l-2 16M4 9h17M3 15h17" />,
  tag: <path d="M3 3h8l10 10-8 8L3 11zM7.500 7.500v.1" />,
  star: (
    <path d="M12 3l2.700 5.800 6.300.7-4.700 4.300 1.300 6.200-5.600-3.200L6.400 20l1.300-6.200L3 9.500l6.300-.7z" />
  ),
  heart: (
    <path d="M12 20S3 14.500 3 8.500C3 3.500 10 3 12 7.500 14 3 21 3.500 21 8.500 21 14.500 12 20 12 20z" />
  ),
  food: (
    <path d="M12 8c-1-1-2.500-1.500-4-1-3 1-4 4-3 8s3 6 5 6c1 0 1-.5 2-.5s1 .5 2 .5c2 0 4-2 5-6s0-7-3-8c-1.500-.5-3 0-4 1zM12 8c0-3 1-5 4-5" />
  ),
  box: <path d="M4 11v7l8 3 8-3v-7M4 11l8-3 8 3-8 3zM12 14v7M4 11L2 7l8-3 2 4 2-4 8 3-2 4" />,
};

export const REF_ICONS = Object.keys(SHAPES);

export const REF_COLORS = [
  'gray',
  'red',
  'orange',
  'yellow',
  'green',
  'teal',
  'blue',
  'purple',
  'pink',
] as const;

/** Not one of the icons a ref type can be given. */
export function FolderIcon() {
  return (
    <svg
      className={`${styles.icon ?? ''} ${styles.gray ?? ''}`}
      viewBox="0 0 24 24"
      aria-hidden="true"
      focusable="false"
    >
      <path d="M3 6h6l2 2h10v11H3z" />
    </svg>
  );
}

export function RefIcon({ icon, color }: { icon: string; color: string }) {
  return (
    <svg
      className={`${styles.icon ?? ''} ${styles[color] ?? ''}`}
      viewBox="0 0 24 24"
      aria-hidden="true"
      focusable="false"
    >
      {SHAPES[icon] ?? SHAPES.tag}
    </svg>
  );
}
