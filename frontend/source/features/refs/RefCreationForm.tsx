// The form that creates a ref: in its own dialog, or inside the one that attaches.

import { useQueryClient } from '@tanstack/react-query';
import { useRef, useState, type ReactNode } from 'react';
import { FormattedMessage, useIntl } from 'react-intl';
import { Button } from '../../components/Button';
import { Notice } from '../../components/Notice';
import { createRef, type RefDetail } from '../../generated';
import { useErrorMessage } from '../../localization/errorMessages';
import { callApi } from '../account/api';
import { invalidateAnnotations } from './api';
import styles from './dialogs.module.css';
import { lastRefType, lastUsedFirst, rememberRefType } from './refCreation';
import { parentUnresolved, parentValue, RefFields, type ParentChoice } from './RefFields';
import { useRefTypes } from './useRefTypes';

export interface NewRef {
  refType?: string | undefined;
  name?: string | undefined;
  parent?: ParentChoice | undefined;
}

interface RefCreationFormProps {
  initial: NewRef;
  /** Name, type then parent, the types last used first: what the name already typed asks for. */
  nameFirst?: boolean;
  /** Whether the form is then emptied for another ref, which keeps the type and the parent. */
  another?: boolean;
  onCreated: (created: RefDetail) => void;
  onCancel: () => void;
  children?: ReactNode;
}

export function RefCreationForm(properties: RefCreationFormProps) {
  const { initial, nameFirst = false, another = false } = properties;
  const intl = useIntl();
  const errorMessage = useErrorMessage();
  const queryClient = useQueryClient();
  const { refTypes } = useRefTypes();
  const [last] = useState(lastRefType);
  const [chosenType, setType] = useState(initial.refType ?? null);
  const [name, setName] = useState(initial.name ?? '');
  const [parent, setParent] = useState(() => parentValue(initial.parent ?? null));
  const [error, setError] = useState<unknown>(null);
  const [saving, setSaving] = useState(false);
  const nameInput = useRef<HTMLInputElement>(null);

  const keys = refTypes.map((type) => type.key);
  const offered = nameFirst ? lastUsedFirst(keys, last) : keys;
  const refType = chosenType ?? (last && keys.includes(last) ? last : (keys[0] ?? ''));
  const unresolved = parentUnresolved(parent);
  const ready = !saving && name.trim() !== '' && refType !== '' && !unresolved;

  const create = () => {
    if (!ready) return;
    const sent = name;
    setSaving(true);
    setError(null);
    void callApi(
      createRef({ body: { refType, name, parent: parent.parent?.identifier ?? null } }),
    ).then(
      async (created) => {
        rememberRefType(refType);
        properties.onCreated(created);
        if (another) {
          // What was typed meanwhile stays.
          setName((current) => (current === sent ? '' : current));
          setSaving(false);
          nameInput.current?.focus();
        }
        await invalidateAnnotations(queryClient);
      },
      (failure: unknown) => {
        setSaving(false);
        setError(failure);
      },
    );
  };

  return (
    <form
      className={styles.body}
      onSubmit={(event) => {
        event.preventDefault();
        // Portals pass events on to the forms around them.
        event.stopPropagation();
        create();
      }}
    >
      <RefFields
        refType={refType}
        typeOrder={offered}
        name={name}
        parent={parent}
        nameFirst={nameFirst}
        nameInput={nameInput}
        // eslint-disable-next-line jsx-a11y/no-autofocus -- what the dialog or the gesture asks for
        autoFocus
        onType={setType}
        onName={setName}
        onParent={setParent}
      />
      {properties.children}
      {unresolved && (
        <p className={styles.muted} role="status">
          {intl.formatMessage({ id: 'refForm.chooseOrEmpty' })}
        </p>
      )}
      {error !== null && <Notice tone="error">{errorMessage(error)}</Notice>}
      <div className={styles.actions}>
        <Button onPress={properties.onCancel}>
          <FormattedMessage id="common.cancel" />
        </Button>
        <Button type="submit" variant="primary" isDisabled={!ready}>
          <FormattedMessage id="refForm.createAction" />
        </Button>
      </div>
    </form>
  );
}
