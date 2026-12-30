// Narrows the view to the photos with at least a number of stars.

import { Menu, MenuItem, MenuTrigger, Popover } from 'react-aria-components';
import { useIntl } from 'react-intl';
import { Button } from '../../components/Button';
import menu from '../../components/ContextMenu.module.css';
import { Icon } from '../../components/Icon';
import { useLocalization } from '../../localization/context';
import styles from './RatingFilter.module.css';

interface RatingFilterProps {
  /** Absent when every photo is shown. */
  rating: number | undefined;
  onChange: (rating: number | undefined) => void;
}

export function RatingFilter({ rating, onChange }: RatingFilterProps) {
  const intl = useIntl();
  const { numbers } = useLocalization();
  const atLeast = (count: number) =>
    count === 0
      ? intl.formatMessage({ id: 'rating.any' })
      : intl.formatMessage({ id: 'rating.atLeast' }, { count });
  const name = intl.formatMessage({ id: 'rating.filter' });
  return (
    <MenuTrigger>
      <Button
        variant="quiet"
        className={rating === undefined ? '' : (styles.active ?? '')}
        aria-label={name}
      >
        <span title={name}>
          <Icon name="star" />
          {rating !== undefined && numbers.integer(rating)}
        </span>
      </Button>
      <Popover className={menu.popover ?? ''}>
        <Menu
          className={menu.menu ?? ''}
          selectionMode="single"
          selectedKeys={[rating ?? 0]}
          onAction={(key) => {
            onChange(Number(key) || undefined);
          }}
        >
          {[0, 1, 2, 3, 4, 5].map((count) => (
            <MenuItem
              key={count}
              id={count}
              className={`${menu.item ?? ''} ${styles.item ?? ''}`}
              textValue={atLeast(count)}
            >
              {atLeast(count)}
            </MenuItem>
          ))}
        </Menu>
      </Popover>
    </MenuTrigger>
  );
}
