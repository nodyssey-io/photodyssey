// Above the grid, the last ref of the trail: what it is, its text, and what speaks of it.

import { useQuery } from '@tanstack/react-query';
import { useState } from 'react';
import { FormattedMessage, useIntl } from 'react-intl';
import { Button } from '../../components/Button';
import { ContextMenu } from '../../components/ContextMenu';
import { Icon } from '../../components/Icon';
import type { RefDetail } from '../../generated';
import { AnnotatedTextView } from '../captions/AnnotatedTextView';
import { imageAddress } from '../library/api';
import { NARROW_SCREEN, useMediaQuery } from '../library/useMediaQuery';
import { backlinksQuery, refQuery } from './api';
import { EditRefDialog } from './EditRefDialog';
import { RefIcon } from './RefIcon';
import styles from './RefHeader.module.css';
import { RefLinkButton } from './RefLinkButton';
import { RefParents } from './RefParents';
import { ShareDialog } from '../shareLinks/ShareDialog';
import { SharedMark } from './SharedMark';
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
  onClearSelection: () => void;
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
  onClearSelection,
}: RefHeaderProps & { refNode: RefDetail }) {
  const intl = useIntl();
  const { find, nameOf } = useRefTypes();
  const [dialog, setDialog] = useState<'edit' | 'merge' | 'delete' | 'share' | null>(null);
  const backlinks = useQuery({ ...backlinksQuery(refNode.identifier), enabled: !folded });
  const type = find(refNode.refType);
  const close = () => {
    setDialog(null);
  };
  // A narrow screen has room for one button: the others are in a menu.
  const narrow = useMediaQuery(NARROW_SCREEN);
  const [menuAt, setMenuAt] = useState<{ x: number; y: number } | null>(null);
  const others = [
    { id: 'edit', label: intl.formatMessage({ id: 'common.edit' }) },
    { id: 'merge', label: intl.formatMessage({ id: 'header.merge' }) },
    { id: 'delete', label: intl.formatMessage({ id: 'header.delete' }) },
  ] as const;

  return (
    // Escape does the same from the keyboard.
    // eslint-disable-next-line jsx-a11y/click-events-have-key-events, jsx-a11y/no-noninteractive-element-interactions
    <section
      className={styles.header}
      aria-label={intl.formatMessage({ id: 'header.label' }, { name: refNode.name })}
      data-no-shortcuts
      onClick={(event) => {
        const target = event.target as HTMLElement;
        // Dialogs and menus pass their clicks on; controls and selected text keep their role.
        if (!event.currentTarget.contains(target)) return;
        if (target.closest('a, button, input, [role="button"], [role="link"]')) return;
        if (window.getSelection()?.isCollapsed === false) return;
        onClearSelection();
      }}
    >
      <div className={styles.line}>
        <RefIcon icon={type?.icon ?? 'tag'} color={type?.color ?? 'gray'} />
        <h2 className={styles.name}>{refNode.name}</h2>
        {refNode.shared && <SharedMark />}
        <span className={styles.muted}>{nameOf(refNode.refType)}</span>
        <RefParents ancestors={refNode.ancestors} />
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
                  setDialog('share');
                }}
              >
                <FormattedMessage id="menu.share" />
              </Button>
              {narrow ? (
                <Button
                  aria-label={intl.formatMessage({ id: 'menu.actionsFor' }, { name: refNode.name })}
                  onPress={(event) => {
                    const box = event.target.getBoundingClientRect();
                    setMenuAt({ x: box.left + box.width / 2, y: box.bottom });
                  }}
                >
                  <Icon name="more" />
                </Button>
              ) : (
                others.map(({ id, label }) => (
                  <Button
                    key={id}
                    onPress={() => {
                      setDialog(id);
                    }}
                  >
                    {label}
                  </Button>
                ))
              )}
            </div>
          </div>
        </div>
      )}
      {menuAt && (
        <ContextMenu
          label={intl.formatMessage({ id: 'menu.actionsFor' }, { name: refNode.name })}
          at={menuAt}
          actions={others.map(({ id, label }) => ({
            id,
            label,
            run: () => {
              setDialog(id);
            },
          }))}
          onClose={() => {
            setMenuAt(null);
          }}
        />
      )}
      {dialog === 'share' && <ShareDialog refNode={refNode} onClose={close} />}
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
