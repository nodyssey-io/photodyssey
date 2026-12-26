// One foldable section per type that has refs.

import { useQuery } from '@tanstack/react-query';
import { useState } from 'react';
import { useIntl } from 'react-intl';
import { Button } from 'react-aria-components';
import { useContextMenu } from '../../components/ContextMenu';
import { Icon } from '../../components/Icon';
import { Notice } from '../../components/Notice';
import { useLibrarySource, type ShownRefType } from '../library/source';
import { useLocalization } from '../../localization/context';
import { useErrorMessage } from '../../localization/errorMessages';
import { RefIcon } from './RefIcon';
import { matchesFilter } from './refLabels';
import type { RefMenus } from './refMenus';
import styles from './RefSections.module.css';
import { RefTree } from './RefTree';
import { useShownRefTypes } from './useShownRefTypes';

/** Above this many entries, a section can be filtered. */
const FILTERED_ABOVE = 20;

interface RefSectionsProps {
  chosen: readonly string[];
  onChoose: (identifier: string, add: boolean) => void;
  onDropSelection: ((identifier: string) => void) | undefined;
  menus: RefMenus | undefined;
}

interface FoldingProps {
  /** The keys of the unfolded sections of the panel. */
  openSections: readonly string[];
  onToggleSection: (key: string) => void;
}

export function RefSections({
  openSections,
  onToggleSection,
  ...properties
}: RefSectionsProps & FoldingProps) {
  const { refTypes } = useShownRefTypes();
  return refTypes
    .filter((type) => type.refCount > 0)
    .map((type) => (
      <Section
        key={type.key}
        refType={type}
        open={openSections.includes(type.key)}
        onToggle={() => {
          onToggleSection(type.key);
        }}
        {...properties}
      />
    ));
}

interface SectionProps extends RefSectionsProps {
  refType: ShownRefType;
  open: boolean;
  onToggle: () => void;
}

function Section({ refType, open, onToggle, ...properties }: SectionProps) {
  const { nameOf } = useShownRefTypes();
  const name = nameOf(refType.key);
  const intl = useIntl();
  const { menus } = properties;
  const context = useContextMenu((element) => (menus ? { value: refType, element } : null));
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
        {menus && (
          <Button
            className={styles.more ?? ''}
            aria-label={intl.formatMessage({ id: 'menu.actionsFor' }, { name })}
            onPress={(event) => {
              context.openBeside({ value: refType, element: event.target });
            }}
          >
            <Icon name="more" />
          </Button>
        )}
      </div>
      {menus?.section(context.menu, context.close)}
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
  const refs = useQuery(useLibrarySource().queries.refsOfType(refType));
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
