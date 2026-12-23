import { useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { FormattedMessage, useIntl } from 'react-intl';
import { Button } from '../../components/Button';
import { Dialog } from '../../components/Dialog';
import { Notice } from '../../components/Notice';
import { createRef, type RefDetail } from '../../generated';
import { useErrorMessage } from '../../localization/errorMessages';
import { callApi } from '../account/api';
import { invalidateAnnotations } from './api';
import styles from './dialogs.module.css';
import { RefFields, type ParentChoice } from './RefFields';
import { useRefTypes } from './useRefTypes';

export function CreateRefDialog({
  onCreated,
  onClose,
}: {
  onCreated: (created: RefDetail) => void;
  onClose: () => void;
}) {
  const intl = useIntl();
  const errorMessage = useErrorMessage();
  const queryClient = useQueryClient();
  const { refTypes } = useRefTypes();
  const [chosenType, setType] = useState<string | null>(null);
  const [name, setName] = useState('');
  const [parent, setParent] = useState<ParentChoice | null>(null);
  const [error, setError] = useState<unknown>(null);
  const [saving, setSaving] = useState(false);
  const refType = chosenType ?? refTypes[0]?.key ?? '';

  return (
    <Dialog title={intl.formatMessage({ id: 'refForm.create' })} isOpen onClose={onClose}>
      <form
        className={styles.body}
        onSubmit={(event) => {
          event.preventDefault();
          event.stopPropagation();
          if (!name.trim() || !refType) return;
          setSaving(true);
          setError(null);
          void callApi(
            createRef({ body: { refType, name, parent: parent?.identifier ?? null } }),
          ).then(
            async (created) => {
              await invalidateAnnotations(queryClient);
              onCreated(created);
            },
            (failure: unknown) => {
              setSaving(false);
              setError(failure);
            },
          );
        }}
      >
        <RefFields
          refType={refType}
          name={name}
          parent={parent}
          // eslint-disable-next-line jsx-a11y/no-autofocus -- what the dialog or the gesture asks for
          autoFocus
          onType={setType}
          onName={setName}
          onParent={setParent}
        />
        {error !== null && <Notice tone="error">{errorMessage(error)}</Notice>}
        <div className={styles.actions}>
          <Button onPress={onClose}>
            <FormattedMessage id="common.cancel" />
          </Button>
          <Button type="submit" variant="primary" isDisabled={saving || !name.trim()}>
            <FormattedMessage id="refForm.createAction" />
          </Button>
        </div>
      </form>
    </Dialog>
  );
}
