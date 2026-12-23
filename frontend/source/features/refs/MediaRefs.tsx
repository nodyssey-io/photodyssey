// The refs of one photo, grouped by type, with how each came to it.

import { useQueryClient } from '@tanstack/react-query';
import { defineMessages, FormattedMessage, useIntl, type MessageDescriptor } from 'react-intl';
import { Button } from '../../components/Button';
import { Icon } from '../../components/Icon';
import type { MediaDetail, RefOrigin } from '../../generated';
import { useAnnotationCommands } from './annotationCommands';
import { RefGroupTitle, useGroupedByType } from './groupedByType';
import styles from './MediaRefs.module.css';
import { applyOperation } from './operations';
import { parentHints } from './refLabels';
import { RefLinkButton } from './RefLinkButton';
import { useAccountIdentifier } from './useAccount';

const origins: Record<RefOrigin, MessageDescriptor> = defineMessages({
  manual: { id: 'refs.origin.manual' },
  caption: { id: 'refs.origin.caption' },
  metadata: { id: 'refs.origin.metadata' },
});

export function MediaRefs({ item }: { item: MediaDetail }) {
  const intl = useIntl();
  const queryClient = useQueryClient();
  const account = useAccountIdentifier();
  const commands = useAnnotationCommands();
  const group = useGroupedByType();
  const hints = parentHints(item.refs.map((entry) => entry.refNode));
  const selection = { kind: 'list' as const, identifiers: [item.identifier] };

  return (
    <section className={styles.refs}>
      <h3>
        <FormattedMessage id="refs.title" />
      </h3>
      {group(item.refs).map(({ key, entries }) => (
        <div key={key}>
          <RefGroupTitle refType={key} />
          <ul>
            {entries.map(({ refNode, origins: cameFrom }) => (
              <li key={refNode.identifier}>
                <span className={styles.name}>
                  <RefLinkButton refNode={refNode} />
                  {hints.get(refNode.identifier) && (
                    <span className={styles.muted}>{hints.get(refNode.identifier)}</span>
                  )}
                </span>
                <span className={styles.origin}>
                  {cameFrom.map((origin) => intl.formatMessage(origins[origin])).join(', ')}
                </span>
                {cameFrom.every((origin) => origin === 'caption') ? (
                  <span className={styles.noAction} />
                ) : (
                  <Button
                    variant="quiet"
                    className={styles.action}
                    aria-label={intl.formatMessage({ id: 'refs.detach' }, { name: refNode.name })}
                    onPress={() => {
                      void applyOperation(queryClient, account, selection, {
                        kind: 'detach',
                        refs: [refNode.identifier],
                      });
                    }}
                  >
                    <Icon name="cross" />
                  </Button>
                )}
              </li>
            ))}
          </ul>
        </div>
      ))}
      <Button
        onPress={() => {
          commands.attach({ selection, count: 1 });
        }}
      >
        <FormattedMessage id="refs.add" />
      </Button>
    </section>
  );
}
