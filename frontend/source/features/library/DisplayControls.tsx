// The order and the grouping, in the toolbar.

import { defineMessages, useIntl, type MessageDescriptor } from 'react-intl';
import { Button } from '../../components/Button';
import { Icon } from '../../components/Icon';
import type { Display } from './display';
import styles from './DisplayControls.module.css';
import type { Grouping } from './geometry';

export const GROUPINGS: readonly Grouping[] = ['month', 'day', 'none'];

export const groupingNames: Record<Grouping, MessageDescriptor> = defineMessages({
  month: { id: 'display.month' },
  day: { id: 'display.day' },
  none: { id: 'display.none' },
});

export const orderNames = defineMessages({
  ascending: { id: 'display.oldestFirst' },
  descending: { id: 'display.newestFirst' },
});

interface DisplayControlsProps {
  display: Display;
  onChange: (changes: Partial<Display>) => void;
  onFollowType: (() => void) | undefined;
  /** What giving up one's own choice goes back to; the type's default unless said. */
  followLabel?: string | undefined;
}

export function DisplayControls(properties: DisplayControlsProps) {
  const { display, onChange, onFollowType } = properties;
  const intl = useIntl();
  const { sortOrder, grouping } = display;
  const order = intl.formatMessage(orderNames[sortOrder]);
  const follow = properties.followLabel ?? intl.formatMessage({ id: 'display.followType' });
  return (
    <>
      <Button
        variant="quiet"
        aria-label={order}
        onPress={() => {
          onChange({ sortOrder: sortOrder === 'ascending' ? 'descending' : 'ascending' });
        }}
      >
        <span title={order}>
          <Icon name={sortOrder === 'ascending' ? 'ascending' : 'descending'} />
        </span>
      </Button>
      <select
        className={styles.grouping}
        aria-label={intl.formatMessage({ id: 'display.grouping' })}
        value={grouping}
        onChange={(event) => {
          onChange({ grouping: event.target.value as Grouping });
        }}
      >
        {GROUPINGS.map((each) => (
          <option key={each} value={each}>
            {intl.formatMessage(groupingNames[each])}
          </option>
        ))}
      </select>
      {onFollowType && (
        <Button variant="quiet" aria-label={follow} onPress={onFollowType}>
          <span title={follow}>
            <Icon name="reset" />
          </span>
        </Button>
      )}
    </>
  );
}
