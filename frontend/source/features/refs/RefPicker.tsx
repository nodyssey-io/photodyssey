// Choosing a ref by typing: a combobox over the suggestions of the server, which can end with the
// creation of one.

import { keepPreviousData, useQuery, useQueryClient } from '@tanstack/react-query';
import { useEffect, useId, useRef, useState } from 'react';
import { FormattedMessage, useIntl } from 'react-intl';
import type { FolderNode } from '../../generated';
import { useLocalization } from '../../localization/context';
import { searchFolders, type FoundFolder } from '../library/folders';
import { useDebounced } from '../library/useDebounced';
import { suggestionsQuery, type Candidate, type CandidateQuery } from './api';
import { FolderIcon, RefIcon } from './RefIcon';
import { parentHints } from './refLabels';
import { SharedMark } from './SharedMark';
import styles from './RefPicker.module.css';
import { readTypedRef } from './typedRef';
import { useRefTypes } from './useRefTypes';

interface RefPickerProps {
  label: string;
  autoFocus?: boolean;
  /** Refs that cannot be chosen. */
  exclude?: readonly string[];
  onPick: (ref: Candidate) => void;
  /** Every ref, unless only some are to be offered. */
  source?: CandidateQuery | undefined;
  /**
   * Given when the ref can also be created: with the type when "type/name" was typed, without one
   * when it is still to be asked.
   */
  onCreate?: ((refType: string | null, name: string) => void) | undefined;
  /** Given when directories are searched too, by their name. */
  folders?: { nodes: readonly FolderNode[]; onPick: (folder: string) => void } | undefined;
  /** As a field of a form: it shows the choice made, and lists only while something is typed. */
  field?: PickerField | undefined;
}

export interface PickerField {
  text: string;
  /** The path of the ref chosen, empty without one. */
  chosen: string;
  onText: (text: string) => void;
}

type Option =
  | { kind: 'ref'; ref: Candidate }
  | { kind: 'folder'; folder: FoundFolder }
  | { kind: 'create'; refType: string; name: string }
  | { kind: 'chooseType'; name: string };

export function RefPicker(properties: RefPickerProps) {
  const { label, autoFocus, exclude = [], onPick, onCreate, folders, field } = properties;
  const source: CandidateQuery = properties.source ?? suggestionsQuery;
  const intl = useIntl();
  const { numbers } = useLocalization();
  const { refTypes, find, nameOf } = useRefTypes();
  const identifier = useId();
  const [ownText, setOwnText] = useState('');
  const [active, setActive] = useState(0);
  const [unfolded, setUnfolded] = useState(false);
  const text = field ? field.text : ownText;
  const open = !field || unfolded;
  // The choice made is not a search: everything is offered beside it.
  const searched = field && text === field.chosen ? '' : text;
  const list = useRef<HTMLDivElement>(null);
  const queryClient = useQueryClient();
  const typed = useRef(searched);
  useEffect(() => {
    typed.current = searched;
  }, [searched]);

  const asked = useDebounced(searched, 100);
  const suggestions = useQuery({
    ...source(asked),
    placeholderData: keepPreviousData,
    enabled: open,
  });
  // Enter must not take a suggestion made for a text typed before.
  const fresh = asked === searched && !suggestions.isPlaceholderData && !suggestions.isPending;

  const optionsFor = (forText: string, all: readonly Candidate[]): Option[] => {
    if (!open) return [];
    const refs = all.filter((ref) => !exclude.includes(ref.identifier));
    const found: Option[] = refs.map((ref) => ({ kind: 'ref', ref }));
    for (const folder of searchFolders(folders?.nodes ?? [], forText)) {
      found.push({ kind: 'folder', folder });
    }
    const named = onCreate && forText.trim() ? readTypedRef(forText, refTypes) : null;
    if (!named?.name) return found;
    const exists = refs.some(
      (ref) => ref.refType === named.refType && ref.name.toLowerCase() === named.name.toLowerCase(),
    );
    if (named.refType === null) found.push({ kind: 'chooseType', name: named.name });
    else if (!exists) found.push({ kind: 'create', refType: named.refType, name: named.name });
    return found;
  };
  const options = optionsFor(searched, suggestions.data?.refs ?? []);
  const refs = options.flatMap((option) => (option.kind === 'ref' ? [option.ref] : []));
  const hints = parentHints(refs);
  const current = Math.min(active, options.length - 1);

  const choose = (option: Option | undefined) => {
    switch (option?.kind) {
      case 'ref':
        setUnfolded(false);
        onPick(option.ref);
        break;
      case 'folder':
        folders?.onPick(option.folder.key);
        break;
      case 'create':
        onCreate?.(option.refType, option.name);
        break;
      case 'chooseType':
        onCreate?.(null, option.name);
        break;
    }
  };
  /** Enter pressed before the suggestions arrived: they are waited for, then the first is taken. */
  const chooseFirstWhenKnown = () => {
    const wanted = searched;
    void queryClient.query(source(wanted)).then((data) => {
      if (typed.current === wanted) choose(optionsFor(wanted, data.refs)[0]);
    });
  };

  useEffect(() => {
    list.current?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: 'nearest' });
  }, [current, options.length]);

  const optionId = (position: number) => `${identifier}-option-${String(position)}`;

  return (
    <div className={styles.picker}>
      <label htmlFor={`${identifier}-input`} className={styles.label}>
        {label}
      </label>
      <input
        id={`${identifier}-input`}
        className={styles.input}
        role="combobox"
        aria-expanded={options.length > 0}
        aria-controls={`${identifier}-list`}
        aria-activedescendant={options.length > 0 ? optionId(current) : undefined}
        aria-autocomplete="list"
        autoComplete="off"
        // eslint-disable-next-line jsx-a11y/no-autofocus -- the dialog opens to type in it
        autoFocus={autoFocus}
        value={text}
        onChange={(event) => {
          if (field) field.onText(event.target.value);
          else setOwnText(event.target.value);
          setUnfolded(true);
          setActive(0);
        }}
        // Typing replaces the choice made instead of adding to it.
        onFocus={(event) => {
          if (field) event.target.select();
        }}
        onBlur={() => {
          setUnfolded(false);
        }}
        onKeyDown={(event) => {
          if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
            event.preventDefault();
            if (!open) {
              setUnfolded(true);
              return;
            }
            const step = event.key === 'ArrowDown' ? 1 : -1;
            setActive((current + step + options.length) % Math.max(1, options.length));
          } else if (event.key === 'Enter') {
            // Without a list, Enter belongs to the form.
            if (!open) return;
            event.preventDefault();
            if (fresh) choose(options[current]);
            else chooseFirstWhenKnown();
          } else if (event.key === 'Escape' && field && open) {
            event.preventDefault();
            event.stopPropagation();
            setUnfolded(false);
          }
        }}
      />
      <div
        ref={list}
        id={`${identifier}-list`}
        role="listbox"
        aria-label={label}
        className={styles.options}
        hidden={!open}
      >
        {options.map((option, position) => (
          // The input keeps the focus and takes the keys.
          // eslint-disable-next-line jsx-a11y/click-events-have-key-events
          <div
            key={
              option.kind === 'ref'
                ? option.ref.identifier
                : option.kind === 'folder'
                  ? option.folder.key
                  : option.kind === 'create'
                    ? `create-${option.refType}`
                    : 'choose-type'
            }
            id={optionId(position)}
            role="option"
            tabIndex={-1}
            aria-selected={position === current}
            className={styles.option}
            onPointerMove={() => {
              setActive(position);
            }}
            // Keeps the focus in the input.
            onMouseDown={(event) => {
              event.preventDefault();
            }}
            onClick={() => {
              choose(option);
            }}
          >
            {option.kind === 'ref' ? (
              <>
                <RefIcon
                  icon={find(option.ref.refType)?.icon ?? 'tag'}
                  color={find(option.ref.refType)?.color ?? 'gray'}
                />
                <span className={styles.name}>
                  {option.ref.name}
                  {option.ref.matchedAlias !== null && (
                    <span className={styles.muted}>{option.ref.matchedAlias}</span>
                  )}
                  <span className={styles.muted}>
                    {[nameOf(option.ref.refType), hints.get(option.ref.identifier)]
                      .filter(Boolean)
                      .join(' · ')}
                  </span>
                </span>
                {option.ref.shared && <SharedMark />}
                <span className={styles.count}>{numbers.integer(option.ref.mediaCount)}</span>
              </>
            ) : option.kind === 'folder' ? (
              <>
                <FolderIcon />
                <span className={styles.name}>
                  {option.folder.name}
                  <span className={styles.muted}>
                    {[intl.formatMessage({ id: 'picker.folder' }), option.folder.parents]
                      .filter(Boolean)
                      .join(' · ')}
                  </span>
                </span>
                <span className={styles.count}>{numbers.integer(option.folder.count)}</span>
              </>
            ) : option.kind === 'chooseType' ? (
              <span className={styles.name}>
                <FormattedMessage id="picker.create" values={{ name: option.name }} />
              </span>
            ) : (
              <>
                <RefIcon
                  icon={find(option.refType)?.icon ?? 'tag'}
                  color={find(option.refType)?.color ?? 'gray'}
                />
                <span className={styles.name}>
                  <FormattedMessage
                    id="picker.createAs"
                    values={{ name: option.name, type: nameOf(option.refType) }}
                  />
                </span>
              </>
            )}
          </div>
        ))}
      </div>
      <p role="status" className="visually-hidden">
        {open &&
          fresh &&
          intl.formatMessage(
            { id: 'picker.results' },
            {
              count: options.filter(({ kind }) => kind === 'ref' || kind === 'folder').length,
            },
          )}
      </p>
    </div>
  );
}
