// The stars of one photo or of a selection, given with the mouse or a finger.

import { useQueryClient } from '@tanstack/react-query';
import { useId } from 'react';
import { ToggleButton, ToggleButtonGroup } from 'react-aria-components';
import { FormattedMessage, useIntl } from 'react-intl';
import { Button } from '../../components/Button';
import { Icon } from '../../components/Icon';
import type { AnnotationTarget } from '../refs/annotationCommands';
import { applyRating } from '../refs/operations';
import { useAccountIdentifier } from '../refs/useAccount';
import styles from './RatingSection.module.css';

interface RatingSectionProps {
  target: AnnotationTarget;
  /** Null when the photos do not all have the same. */
  rating: number | null;
}

export function RatingSection({ target, rating }: RatingSectionProps) {
  const intl = useIntl();
  const queryClient = useQueryClient();
  const account = useAccountIdentifier();
  const title = useId();
  const rate = (next: number) => {
    applyRating(queryClient, account, target.selection, next);
  };

  return (
    <section>
      <h3 id={title}>
        <FormattedMessage id="rating.title" />
      </h3>
      <div className={styles.row}>
        <ToggleButtonGroup
          className={styles.stars ?? ''}
          aria-labelledby={title}
          selectionMode="single"
          selectedKeys={rating ? [rating] : []}
          onSelectionChange={(keys) => {
            // The chosen one pressed again leaves none.
            rate(Number([...keys][0] ?? 0));
          }}
        >
          {[1, 2, 3, 4, 5].map((count) => (
            <ToggleButton
              key={count}
              id={count}
              className={styles.star ?? ''}
              data-filled={(rating !== null && count <= rating) || undefined}
              aria-label={intl.formatMessage({ id: 'rating.stars' }, { count })}
            >
              <Icon name={rating !== null && count <= rating ? 'star' : 'starEmpty'} />
            </ToggleButton>
          ))}
        </ToggleButtonGroup>
        {rating !== 0 && (
          <Button
            variant="quiet"
            aria-label={intl.formatMessage({ id: 'rating.remove' })}
            onPress={() => {
              rate(0);
            }}
          >
            <Icon name="cross" />
          </Button>
        )}
      </div>
      {rating === null && (
        <p className={styles.mixed}>
          <FormattedMessage id="rating.mixed" />
        </p>
      )}
    </section>
  );
}
