// One foldable section per type that has refs.

import { useQuery } from '@tanstack/react-query';
import { useState } from 'react';
import { useIntl } from 'react-intl';
import { Button } from 'react-aria-components';
import { useContextMenu } from '../../components/ContextMenu';
import { Icon } from '../../components/Icon';
import { Notice } from '../../components/Notice';
import type { RefType } from '../../generated';
import { useLocalization } from '../../localization/context';
import { useErrorMessage } from '../../localization/errorMessages';
import { refsOfTypeQuery } from './api';
import { RefIcon } from './RefIcon';
import { matchesFilter } from './refLabels';
import { SectionMenu } from './RefMenu';
import styles from './RefSections.module.css';
import { RefTree } from './RefTree';
import { RefTypeDialog } from './RefTypeDialog';
import { useOpenSections } from './sections';
import { useRefTypes } from './useRefTypes';

/** Above this many entries, a section can be filtered. */
const FILTERED_ABOVE = 20;

interface RefSectionsProps {
  chosen: readonly string[];
  onChoose: (identifier: string, add: boolean) => void;
  onDropSelection: ((identifier: string) => void) | undefined;
}

export function RefSections(properties: RefSectionsProps) {
  const { refTypes } = useRefTypes();
  const [open, toggle] = useOpenSections();
  return refTypes
    .filter((type) => type.refCount > 0)
    .map((type) => (
      <Section
        key={type.key}
        refType={type}
        open={open.includes(type.key)}
        onToggle={() => {
          toggle(type.key);
        }}
        {...properties}
      />
    ));
}

interface SectionProps extends RefSectionsProps {
  refType: RefType;
  open: boolean;
  onToggle: () => void;
}

function Section({ refType, open, onToggle, ...properties }: SectionProps) {
  const { nameOf } = useRefTypes();
  const name = nameOf(refType.key);
  const intl = useIntl();
  const [editing, setEditing] = useState(false);
  const context = useContextMenu((element) => ({ value: refType, element }));
  return (
    <section className={styles.section}>
      {/* The buttons inside take the keys and the pointer. */}
      <div className={styles.title} {...context.handlers}>
        <h2 className={styles.grow}>
          <button
            type="button"
            className={styles.heading}
            aria-expanded={open}
            onClick={() => {
              if (!context.held.current) onToggle();
            }}
          >
            <span aria-hidden="true" className={open ? styles.open : styles.closed} />
            <RefIcon icon={refType.icon} color={refType.color} />
            <span>{name}</span>
          </button>
        </h2>
        <Button
          className={styles.more ?? ''}
          aria-label={intl.formatMessage({ id: 'menu.actionsFor' }, { name })}
          onPress={(event) => {
            context.openBeside({ value: refType, element: event.target });
          }}
        >
          <Icon name="more" />
        </Button>
      </div>
      {context.menu && (
        <SectionMenu
          menu={context.menu}
          onClose={context.close}
          onEditType={() => {
            setEditing(true);
          }}
        />
      )}
      {editing && (
        <RefTypeDialog
          refType={refType}
          onClose={() => {
            setEditing(false);
          }}
        />
      )}
      {open && <Entries refType={refType.key} name={name} {...properties} />}
    </section>
  );
}

function Entries({
  refType,
  name,
  ...properties
}: RefSectionsProps & { refType: string; name: string }) {
  const intl = useIntl();
  const { compareNames } = useLocalization();
  const errorMessage = useErrorMessage();
  const refs = useQuery(refsOfTypeQuery(refType));
  const [text, setText] = useState('');
  if (refs.isError) return <Notice tone="error">{errorMessage(refs.error)}</Notice>;
  const all = refs.data?.refs ?? [];
  const shown = all
    .filter((ref) => text.trim() === '' || matchesFilter(ref, text))
    .sort((first, second) => compareNames(first.name, second.name));

  return (
    <>
      {all.length > FILTERED_ABOVE && (
        <input
          type="search"
          className={styles.filter}
          aria-label={intl.formatMessage({ id: 'sections.filter' }, { name })}
          placeholder={intl.formatMessage({ id: 'sections.filterPlaceholder' })}
          value={text}
          onChange={(event) => {
            setText(event.target.value);
          }}
        />
      )}
      <RefTree label={name} refType={refType} refs={shown} {...properties} />
    </>
  );
}
