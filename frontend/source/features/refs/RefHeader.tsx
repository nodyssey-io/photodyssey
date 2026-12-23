// Above the grid, the last ref of the trail: what it is, its text, and what speaks of it.

import { useQuery } from '@tanstack/react-query';
import { useState } from 'react';
import { FormattedMessage, useIntl } from 'react-intl';
import { Button } from '../../components/Button';
import type { RefDetail } from '../../generated';
import { AnnotatedTextView } from '../captions/AnnotatedTextView';
import { imageAddress } from '../library/api';
import { backlinksQuery, refQuery } from './api';
import { EditRefDialog } from './EditRefDialog';
import { RefIcon } from './RefIcon';
import styles from './RefHeader.module.css';
import { RefLinkButton } from './RefLinkButton';
import { DeleteRefDialog, MergeRefDialog } from './RemoveRefDialogs';
import type { Cover } from './refForm';
import { useRefTypes } from './useRefTypes';

interface RefHeaderProps {
  identifier: string;
  folded: boolean;
  onFold: (folded: boolean) => void;
  selectedPhoto: Cover | null;
  onDeleted: (identifier: string) => void;
  onMerged: (identifier: string, into: string) => void;
}

export function RefHeader(properties: RefHeaderProps) {
  const ref = useQuery(refQuery(properties.identifier));
  // Kept apart from the query: a dialog stays open while the ref is asked again.
  if (!ref.data) return null;
  return <Header key={properties.identifier} refNode={ref.data} {...properties} />;
}

function Header({
  refNode,
  folded,
  onFold,
  selectedPhoto,
  onDeleted,
  onMerged,
}: RefHeaderProps & { refNode: RefDetail }) {
  const intl = useIntl();
  const { find, nameOf } = useRefTypes();
  const [dialog, setDialog] = useState<'edit' | 'merge' | 'delete' | null>(null);
  const backlinks = useQuery({ ...backlinksQuery(refNode.identifier), enabled: !folded });
  const type = find(refNode.refType);
  const close = () => {
    setDialog(null);
  };

  return (
    <section
      className={styles.header}
      aria-label={intl.formatMessage({ id: 'header.label' }, { name: refNode.name })}
      data-no-shortcuts
    >
      <div className={styles.line}>
        <RefIcon icon={type?.icon ?? 'tag'} color={type?.color ?? 'gray'} />
        <h2 className={styles.name}>{refNode.name}</h2>
        <span className={styles.muted}>{nameOf(refNode.refType)}</span>
        {refNode.ancestors.length > 0 && (
          <span className={styles.parents}>
            {[...refNode.ancestors].reverse().map((ancestor, position) => (
              <RefLinkButton
                key={ancestor.identifier}
                refNode={{
                  ...ancestor,
                  ancestors: refNode.ancestors.slice(0, -1 - position),
                }}
              />
            ))}
          </span>
        )}
        <Button
          variant="quiet"
          className={styles.fold}
          aria-expanded={!folded}
          onPress={() => {
            onFold(!folded);
          }}
        >
          {folded ? <FormattedMessage id="header.unfold" /> : <FormattedMessage id="header.fold" />}
        </Button>
      </div>
      {!folded && (
        <div className={styles.body}>
          {refNode.cover && (
            <img
              className={styles.cover}
              src={imageAddress(refNode.cover, 'thumbnail')}
              alt={intl.formatMessage({ id: 'refForm.cover' })}
            />
          )}
          <div className={styles.text}>
            {refNode.aliases.length > 0 && (
              <p className={styles.muted}>
                <FormattedMessage
                  id="header.aliases"
                  values={{ names: refNode.aliases.join(', ') }}
                />
              </p>
            )}
            <AnnotatedTextView text={refNode.description} />
            {backlinks.data && backlinks.data.refs.length > 0 && (
              <p className={styles.backlinks}>
                <span className={styles.muted}>
                  <FormattedMessage id="header.backlinks" />
                </span>
                {backlinks.data.refs.map((each) => (
                  <RefLinkButton key={each.identifier} refNode={each} />
                ))}
              </p>
            )}
            <div className={styles.actions}>
              <Button
                onPress={() => {
                  setDialog('edit');
                }}
              >
                <FormattedMessage id="common.edit" />
              </Button>
              <Button
                onPress={() => {
                  setDialog('merge');
                }}
              >
                <FormattedMessage id="header.merge" />
              </Button>
              <Button
                onPress={() => {
                  setDialog('delete');
                }}
              >
                <FormattedMessage id="header.delete" />
              </Button>
            </div>
          </div>
        </div>
      )}
      {dialog === 'edit' && (
        <EditRefDialog
          identifier={refNode.identifier}
          selectedPhoto={selectedPhoto}
          onClose={close}
        />
      )}
      {dialog === 'merge' && (
        <MergeRefDialog
          refNode={refNode}
          onClose={close}
          onMerged={(into) => {
            close();
            onMerged(refNode.identifier, into);
          }}
        />
      )}
      {dialog === 'delete' && (
        <DeleteRefDialog
          refNode={refNode}
          onClose={close}
          onDeleted={() => {
            close();
            onDeleted(refNode.identifier);
          }}
        />
      )}
    </section>
  );
}
