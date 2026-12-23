// Several photos: the refs carried by all and by some, and the captions.

import { useQuery, useQueryClient } from '@tanstack/react-query';
import { FormattedMessage, useIntl } from 'react-intl';
import { Button } from '../../components/Button';
import { Icon } from '../../components/Icon';
import { Notice } from '../../components/Notice';
import type { SelectionRef } from '../../generated';
import { useLocalization } from '../../localization/context';
import { useErrorMessage } from '../../localization/errorMessages';
import { AnnotatedTextView } from '../captions/AnnotatedTextView';
import { useAnnotationCommands, type AnnotationTarget } from './annotationCommands';
import { SelectionSharingSection } from '../shareLinks/MediaSharingSection';
import { selectionSummaryQuery } from './api';
import { RefGroupTitle, useGroupedByType } from './groupedByType';
import styles from './MediaRefs.module.css';
import { applyOperation } from './operations';
import { parentHints } from './refLabels';
import { RefLinkButton } from './RefLinkButton';
import { useAccountIdentifier } from './useAccount';

export function SelectionRefs({ target }: { target: AnnotationTarget }) {
  const { numbers } = useLocalization();
  const errorMessage = useErrorMessage();
  const commands = useAnnotationCommands();
  const summary = useQuery(selectionSummaryQuery(target.selection));
  const data = summary.data;
  const hints = parentHints(data?.refs.map((entry) => entry.refNode) ?? []);
  const onAll = data?.refs.filter((entry) => entry.itemCount === data.itemCount) ?? [];
  const onSome = data?.refs.filter((entry) => entry.itemCount < data.itemCount) ?? [];

  return (
    <>
      <section className={styles.refs}>
        <h3>
          <FormattedMessage id="captions.title" />
        </h3>
        {data?.commonCaption && <AnnotatedTextView text={data.commonCaption} />}
        {data && !data.commonCaption && data.captionedCount > 0 && (
          <p className={styles.muted}>
            <FormattedMessage
              id="captions.differ"
              values={{
                count: data.captionedCount,
                formattedCount: numbers.integer(data.captionedCount),
              }}
            />
          </p>
        )}
        <Button
          onPress={() => {
            commands.writeCaption(target);
          }}
        >
          <FormattedMessage id="captions.write" />
        </Button>
      </section>
      <section className={styles.refs}>
        <h3>
          <FormattedMessage id="refs.title" />
        </h3>
        {summary.isError && <Notice tone="error">{errorMessage(summary.error)}</Notice>}
        {summary.isPending && (
          <p role="status" className={styles.muted}>
            <FormattedMessage id="common.loading" />
          </p>
        )}
        <Entries
          title={<FormattedMessage id="refs.onAll" />}
          entries={onAll}
          hints={hints}
          target={target}
        />
        <Entries
          title={<FormattedMessage id="refs.onSome" />}
          entries={onSome}
          hints={hints}
          target={target}
          partial
        />
        {data && data.refCount > data.refs.length && (
          <p className={styles.muted}>
            <FormattedMessage
              id="refs.more"
              values={{
                count: data.refCount - data.refs.length,
                formattedCount: numbers.integer(data.refCount - data.refs.length),
              }}
            />
          </p>
        )}
        <Button
          onPress={() => {
            commands.attach(target);
          }}
        >
          <FormattedMessage id="refs.add" />
        </Button>
      </section>
      {data && (
        <SelectionSharingSection
          selection={target.selection}
          itemCount={data.itemCount}
          neverSharedCount={data.neverSharedCount}
        />
      )}
    </>
  );
}

function Entries({
  title,
  entries,
  hints,
  target,
  partial = false,
}: {
  title: React.ReactNode;
  entries: readonly SelectionRef[];
  hints: Map<string, string>;
  target: AnnotationTarget;
  partial?: boolean;
}) {
  const intl = useIntl();
  const { numbers } = useLocalization();
  const queryClient = useQueryClient();
  const account = useAccountIdentifier();
  const group = useGroupedByType();
  if (entries.length === 0) return null;
  const apply = (kind: 'attach' | 'detach', identifier: string) => {
    void applyOperation(queryClient, account, target.selection, { kind, refs: [identifier] });
  };

  return (
    <div className={styles.carried}>
      <p className={styles.heading}>{title}</p>
      {group(entries).map(({ key, entries: ofType }) => (
        <div key={key}>
          <RefGroupTitle refType={key} />
          <ul>
            {ofType.map(({ refNode, itemCount, detachableCount }) => (
              <li key={refNode.identifier}>
                <span className={styles.name}>
                  <RefLinkButton refNode={refNode} />
                  {hints.get(refNode.identifier) && (
                    <span className={styles.muted}>{hints.get(refNode.identifier)}</span>
                  )}
                </span>
                {partial && (
                  <>
                    <span className={styles.origin}>{numbers.integer(itemCount)}</span>
                    <Button
                      variant="quiet"
                      className={styles.action}
                      aria-label={intl.formatMessage(
                        { id: 'refs.attachToAll' },
                        { name: refNode.name },
                      )}
                      onPress={() => {
                        apply('attach', refNode.identifier);
                      }}
                    >
                      <span aria-hidden="true" className={styles.plus} />
                    </Button>
                  </>
                )}
                {detachableCount > 0 && (
                  <Button
                    variant="quiet"
                    className={styles.action}
                    aria-label={intl.formatMessage({ id: 'refs.detach' }, { name: refNode.name })}
                    onPress={() => {
                      apply('detach', refNode.identifier);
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
    </div>
  );
}
