// Choosing a ref by typing: a combobox over the suggestions of the server, which can end with the
// creation of one.

import { keepPreviousData, useQuery, useQueryClient } from '@tanstack/react-query';
import { useEffect, useId, useRef, useState } from 'react';
import { FormattedMessage, useIntl } from 'react-intl';
import type { RefSuggestion } from '../../generated';
import { useLocalization } from '../../localization/context';
import { useDebounced } from '../library/useDebounced';
import { suggestionsQuery } from './api';
import { RefIcon } from './RefIcon';
import { parentHints } from './refLabels';
import styles from './RefPicker.module.css';
import { readTypedRef } from './typedRef';
import { useRefTypes } from './useRefTypes';

interface RefPickerProps {
  label: string;
  autoFocus?: boolean;
  /** Refs that cannot be chosen. */
  exclude?: readonly string[];
  onPick: (ref: RefSuggestion) => void;
  /** Given when the ref can also be created. */
  onCreate?: ((refType: string, name: string) => void) | undefined;
}

type Option =
  | { kind: 'ref'; ref: RefSuggestion }
  | { kind: 'create'; refType: string; name: string }
  | { kind: 'chooseType'; name: string };

export function RefPicker({ label, autoFocus, exclude = [], onPick, onCreate }: RefPickerProps) {
  const intl = useIntl();
  const { numbers } = useLocalization();
  const { refTypes, find, nameOf } = useRefTypes();
  const identifier = useId();
  const [text, setText] = useState('');
  const [active, setActive] = useState(0);
  /** The name for which a type is being chosen. */
  const [naming, setNaming] = useState<string | null>(null);
  const list = useRef<HTMLDivElement>(null);
  const queryClient = useQueryClient();
  const typed = useRef(text);
  useEffect(() => {
    typed.current = text;
  }, [text]);

  const asked = useDebounced(text, 100);
  const suggestions = useQuery({ ...suggestionsQuery(asked), placeholderData: keepPreviousData });
  // Enter must not take a suggestion made for a text typed before.
  const fresh = asked === text && !suggestions.isPlaceholderData && !suggestions.isPending;

  const chooseType = naming === null ? null : refTypes.map((type) => type.key);
  const optionsFor = (forText: string, all: readonly RefSuggestion[]): Option[] => {
    if (chooseType) {
      return chooseType.map((refType) => ({ kind: 'create', refType, name: naming ?? '' }));
    }
    const refs = all.filter((ref) => !exclude.includes(ref.identifier));
    const found: Option[] = refs.map((ref) => ({ kind: 'ref', ref }));
    const named = onCreate && forText.trim() ? readTypedRef(forText, refTypes) : null;
    if (!named?.name) return found;
    const exists = refs.some(
      (ref) => ref.refType === named.refType && ref.name.toLowerCase() === named.name.toLowerCase(),
    );
    if (named.refType === null) found.push({ kind: 'chooseType', name: named.name });
    else if (!exists) found.push({ kind: 'create', refType: named.refType, name: named.name });
    return found;
  };
  const options = optionsFor(text, suggestions.data?.refs ?? []);
  const refs = options.flatMap((option) => (option.kind === 'ref' ? [option.ref] : []));
  const hints = parentHints(refs);
  const current = Math.min(active, options.length - 1);

  const choose = (option: Option | undefined) => {
    switch (option?.kind) {
      case 'ref':
        onPick(option.ref);
        break;
      case 'create':
        onCreate?.(option.refType, option.name);
        break;
      case 'chooseType':
        setNaming(option.name);
        setActive(0);
        break;
    }
  };
  /** Enter pressed before the suggestions arrived: they are waited for, then the first is taken. */
  const chooseFirstWhenKnown = () => {
    const wanted = text;
    void queryClient.query(suggestionsQuery(wanted)).then((data) => {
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
        {naming === null ? (
          label
        ) : (
          <FormattedMessage id="picker.typeFor" values={{ name: naming }} />
        )}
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
          setText(event.target.value);
          setActive(0);
          setNaming(null);
        }}
        onKeyDown={(event) => {
          if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
            event.preventDefault();
            const step = event.key === 'ArrowDown' ? 1 : -1;
            setActive((current + step + options.length) % Math.max(1, options.length));
          } else if (event.key === 'Enter') {
            event.preventDefault();
            if (naming !== null || fresh) choose(options[current]);
            else chooseFirstWhenKnown();
          } else if (event.key === 'Escape' && naming !== null) {
            event.preventDefault();
            event.stopPropagation();
            setNaming(null);
          }
        }}
      />
      <div
        ref={list}
        id={`${identifier}-list`}
        role="listbox"
        aria-label={label}
        className={styles.options}
      >
        {options.map((option, position) => (
          // The input keeps the focus and takes the keys.
          // eslint-disable-next-line jsx-a11y/click-events-have-key-events
          <div
            key={
              option.kind === 'ref'
                ? option.ref.identifier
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
                <span className={styles.count}>{numbers.integer(option.ref.mediaCount)}</span>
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
        {fresh && intl.formatMessage({ id: 'picker.results' }, { count: refs.length })}
      </p>
    </div>
  );
}
