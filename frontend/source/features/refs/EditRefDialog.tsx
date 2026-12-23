import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useEffect, useState } from 'react';
import { FormattedMessage, useIntl } from 'react-intl';
import { Button } from '../../components/Button';
import { Dialog } from '../../components/Dialog';
import { Field } from '../../components/Field';
import { Icon } from '../../components/Icon';
import { Notice } from '../../components/Notice';
import { getRef, updateRef, type RefDetail } from '../../generated';
import { useErrorMessage } from '../../localization/errorMessages';
import { ApiError, callApi } from '../account/api';
import { RefTextEditor } from '../captions/RefTextEditor';
import { imageAddress } from '../library/api';
import { invalidateAnnotations, refQuery } from './api';
import styles from './dialogs.module.css';
import { parentUnresolved, RefFields } from './RefFields';
import { changeOf, formOf, unsavedForms, type Cover, type RefForm } from './refForm';
import { WillPublish } from './SharingWarnings';
import { useAccountIdentifier } from './useAccount';

interface EditRefDialogProps {
  identifier: string;
  /** The photo offered as cover: the current one. */
  selectedPhoto: Cover | null;
  onClose: () => void;
}

export function EditRefDialog({ identifier, selectedPhoto, onClose }: EditRefDialogProps) {
  const intl = useIntl();
  const errorMessage = useErrorMessage();
  const ref = useQuery(refQuery(identifier));
  if (ref.data) {
    return <Editor identifier={identifier} initial={ref.data} {...{ selectedPhoto, onClose }} />;
  }
  return (
    <Dialog title={intl.formatMessage({ id: 'refForm.edit' })} isOpen onClose={onClose}>
      <div className={styles.body}>
        {ref.isError ? (
          <Notice tone="error">{errorMessage(ref.error)}</Notice>
        ) : (
          <p role="status">
            <FormattedMessage id="common.loading" />
          </p>
        )}
      </div>
    </Dialog>
  );
}

function Editor({
  identifier,
  initial: loaded,
  selectedPhoto,
  onClose,
}: EditRefDialogProps & { initial: RefDetail }) {
  const intl = useIntl();
  const errorMessage = useErrorMessage();
  const queryClient = useQueryClient();
  const account = useAccountIdentifier();
  const key = `${account}:${identifier}`;
  const [initial, setInitial] = useState(() => unsavedForms.get(key)?.initial ?? formOf(loaded));
  const [form, setForm] = useState(() => unsavedForms.get(key)?.form ?? initial);
  const [error, setError] = useState<unknown>(null);
  const [saving, setSaving] = useState(false);
  const [leaving, setLeaving] = useState(false);
  const [conflict, setConflict] = useState<RefForm | null>(null);
  const [replaced, setReplaced] = useState<RefForm | null>(null);
  const dirty =
    JSON.stringify(changeOf({ ...form, revision: 0 })) !==
      JSON.stringify(changeOf({ ...initial, revision: 0 })) ||
    form.parent.text !== initial.parent.text;
  const unresolved = parentUnresolved(form.parent);
  // Moved inside a shared ref, its photos reach the guests of that one.
  const chosenParent = form.parent.parent?.identifier;
  const moved = chosenParent !== undefined && chosenParent !== initial.parent.parent?.identifier;
  const parent = useQuery({ ...refQuery(chosenParent ?? ''), enabled: moved });
  const publishes = moved && parent.data?.shared === true && loaded.mediaCount > 0;
  const change = (changes: Partial<RefForm>) => {
    setForm((previous) => ({ ...previous, ...changes }));
  };

  useEffect(() => {
    if (dirty) unsavedForms.set(key, { form, initial });
    else unsavedForms.delete(key);
  }, [dirty, key, form, initial]);

  const giveUp = () => {
    unsavedForms.delete(key);
    onClose();
  };
  const leave = () => {
    if (dirty) setLeaving(true);
    else giveUp();
  };

  const save = (revision = form.revision) => {
    if (!form.name.trim() || unresolved) return;
    setSaving(true);
    setError(null);
    setConflict(null);
    void callApi(updateRef({ path: { identifier }, body: changeOf({ ...form, revision }) })).then(
      async (saved) => {
        queryClient.setQueryData(refQuery(identifier).queryKey, saved);
        await invalidateAnnotations(queryClient);
        giveUp();
      },
      async (failure: unknown) => {
        if (failure instanceof ApiError && failure.code === 'revision_conflict') {
          try {
            setConflict(formOf(await callApi(getRef({ path: { identifier } }))));
            setSaving(false);
            return;
          } catch {
            // The failure to save remains the one to report.
          }
        }
        setSaving(false);
        setError(failure);
      },
    );
  };

  return (
    <Dialog title={intl.formatMessage({ id: 'refForm.edit' })} isOpen onClose={leave}>
      <div className={styles.body}>
        <RefFields
          identifier={identifier}
          refType={form.refType}
          name={form.name}
          parent={form.parent}
          onType={(refType) => {
            change({ refType });
          }}
          onName={(name) => {
            change({ name });
          }}
          onParent={(parent) => {
            change({ parent });
          }}
        />
        <fieldset className={styles.radios}>
          <legend className={styles.legend}>
            <FormattedMessage id="refForm.aliases" />
          </legend>
          {form.aliases.map((alias, position) => (
            <div key={position} className={styles.row}>
              <div className={styles.grow}>
                <Field
                  label={intl.formatMessage({ id: 'refForm.alias' }, { number: position + 1 })}
                  value={alias}
                  maxLength={200}
                  onChange={(value) => {
                    change({
                      aliases: form.aliases.map((each, at) => (at === position ? value : each)),
                    });
                  }}
                />
              </div>
              <Button
                variant="quiet"
                aria-label={intl.formatMessage({ id: 'refForm.removeAlias' }, { name: alias })}
                onPress={() => {
                  change({ aliases: form.aliases.filter((_, at) => at !== position) });
                }}
              >
                <Icon name="cross" />
              </Button>
            </div>
          ))}
          <div>
            <Button
              onPress={() => {
                change({ aliases: [...form.aliases, ''] });
              }}
            >
              <FormattedMessage id="refForm.addAlias" />
            </Button>
          </div>
        </fieldset>
        <div>
          <p className={styles.legend}>
            <FormattedMessage id="refForm.description" />
          </p>
          <RefTextEditor
            label={intl.formatMessage({ id: 'refForm.description' })}
            value={form.description}
            onChange={(description) => {
              change({ description });
            }}
            onSubmit={() => {
              if (!conflict) save();
            }}
            onEscape={leave}
          />
        </div>
        <div className={styles.row}>
          {form.cover && (
            <img
              className={styles.thumbnail}
              src={imageAddress(form.cover, 'thumbnail')}
              alt={intl.formatMessage({ id: 'refForm.cover' })}
            />
          )}
          <Button
            isDisabled={!selectedPhoto}
            onPress={() => {
              change({ cover: selectedPhoto });
            }}
          >
            <FormattedMessage id="refForm.useSelected" />
          </Button>
          {form.cover && (
            <Button
              onPress={() => {
                change({ cover: null });
              }}
            >
              <FormattedMessage id="refForm.removeCover" />
            </Button>
          )}
        </div>
        {publishes && <WillPublish into={form.parent.parent?.path ?? ''} />}
        {unresolved && (
          <Notice tone="error">{intl.formatMessage({ id: 'refForm.chooseOrEmpty' })}</Notice>
        )}
        {error !== null && <Notice tone="error">{errorMessage(error)}</Notice>}
        {conflict && (
          <div className={styles.confirm} role="alert">
            <p>
              <FormattedMessage id="refForm.conflict" values={{ name: conflict.name }} />
            </p>
            <blockquote>
              {conflict.description || <FormattedMessage id="captions.emptyVersion" />}
            </blockquote>
            <div className={styles.row}>
              <Button
                onPress={() => {
                  save(conflict.revision);
                }}
              >
                <FormattedMessage id="captions.keepMine" />
              </Button>
              <Button
                onPress={() => {
                  setReplaced(form);
                  setInitial(conflict);
                  setForm(conflict);
                  setConflict(null);
                }}
              >
                <FormattedMessage id="captions.takeTheirs" />
              </Button>
            </div>
          </div>
        )}
        {replaced && (
          <Button
            onPress={() => {
              setForm({ ...replaced, revision: form.revision });
              setReplaced(null);
            }}
          >
            <FormattedMessage id="captions.restoreMine" />
          </Button>
        )}
        {leaving ? (
          <div className={styles.confirm} role="alert">
            <p>
              <FormattedMessage id="refForm.discardQuestion" />
            </p>
            <div className={styles.actions}>
              <Button
                // eslint-disable-next-line jsx-a11y/no-autofocus -- what the dialog or the gesture asks for
                autoFocus
                onPress={() => {
                  setLeaving(false);
                }}
              >
                <FormattedMessage id="captions.keepWriting" />
              </Button>
              <Button onPress={giveUp}>
                <FormattedMessage id="captions.discard" />
              </Button>
            </div>
          </div>
        ) : (
          <div className={styles.actions}>
            <Button onPress={leave}>
              <FormattedMessage id="common.cancel" />
            </Button>
            <Button
              variant="primary"
              isDisabled={saving || !form.name.trim() || unresolved || conflict !== null}
              onPress={() => {
                save();
              }}
            >
              <FormattedMessage id="common.save" />
            </Button>
          </div>
        )}
      </div>
    </Dialog>
  );
}
