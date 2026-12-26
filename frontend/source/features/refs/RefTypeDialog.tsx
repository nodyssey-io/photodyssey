// Creating or changing a type of refs.

import { useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { defineMessages, FormattedMessage, useIntl, type MessageDescriptor } from 'react-intl';
import { Button } from '../../components/Button';
import { Dialog } from '../../components/Dialog';
import { Field } from '../../components/Field';
import { Notice } from '../../components/Notice';
import { SelectField } from '../../components/SelectField';
import {
  createRefType,
  deleteRefType,
  updateRefType,
  type RefColor,
  type RefIcon as IconName,
  type RefType,
  type SortOrder,
} from '../../generated';
import { DEFAULT_DISPLAY } from '../library/display';
import { GROUPINGS, groupingNames, orderNames } from '../library/DisplayControls';
import type { Grouping } from '../library/geometry';
import { useErrorMessage } from '../../localization/errorMessages';
import { callApi } from '../account/api';
import { invalidateAnnotations } from './api';
import styles from './dialogs.module.css';
import { REF_COLORS, REF_ICONS, RefIcon } from './RefIcon';
import { useRefTypes } from './useRefTypes';

const colorNames: Record<RefColor, MessageDescriptor> = defineMessages({
  gray: { id: 'color.gray' },
  red: { id: 'color.red' },
  orange: { id: 'color.orange' },
  yellow: { id: 'color.yellow' },
  green: { id: 'color.green' },
  teal: { id: 'color.teal' },
  blue: { id: 'color.blue' },
  purple: { id: 'color.purple' },
  pink: { id: 'color.pink' },
});

const iconNames: Record<IconName, MessageDescriptor> = defineMessages({
  album: { id: 'icon.album' },
  country: { id: 'icon.country' },
  region: { id: 'icon.region' },
  city: { id: 'icon.city' },
  place: { id: 'icon.place' },
  person: { id: 'icon.person' },
  animal: { id: 'icon.animal' },
  event: { id: 'icon.event' },
  activity: { id: 'icon.activity' },
  camera: { id: 'icon.camera' },
  lens: { id: 'icon.lens' },
  photographer: { id: 'icon.photographer' },
  keyword: { id: 'icon.keyword' },
  tag: { id: 'icon.tag' },
  star: { id: 'icon.star' },
  heart: { id: 'icon.heart' },
  food: { id: 'icon.food' },
  box: { id: 'icon.box' },
});

interface RefTypeDialogProps {
  /** The type to change; absent to create one. */
  refType?: RefType | undefined;
  initialKey?: string;
  onClose: () => void;
}

export function RefTypeDialog({ refType, initialKey = '', onClose }: RefTypeDialogProps) {
  const intl = useIntl();
  const errorMessage = useErrorMessage();
  const queryClient = useQueryClient();
  const [key, setKey] = useState(refType?.key ?? initialKey);
  const [french, setFrench] = useState(refType?.names.fr ?? '');
  const [english, setEnglish] = useState(refType?.names.en ?? '');
  const [icon, setIcon] = useState<IconName>(refType?.icon ?? 'tag');
  const [color, setColor] = useState<RefColor>(refType?.color ?? 'gray');
  const [visible, setVisible] = useState(refType?.visibleToGuests ?? true);
  const [sortOrder, setSortOrder] = useState<SortOrder>(
    refType?.sortOrder ?? DEFAULT_DISPLAY.sortOrder,
  );
  const [grouping, setGrouping] = useState<Grouping>(refType?.grouping ?? DEFAULT_DISPLAY.grouping);
  const [error, setError] = useState<unknown>(null);
  const [saving, setSaving] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const { nameOf } = useRefTypes();
  const builtIn = refType?.builtIn ?? false;

  const run = (call: () => Promise<unknown>) => {
    setError(null);
    setSaving(true);
    void call().then(
      async () => {
        await invalidateAnnotations(queryClient);
        onClose();
      },
      (failure: unknown) => {
        setSaving(false);
        setError(failure);
      },
    );
  };
  const save = () => {
    const names = { fr: french.trim() || null, en: english.trim() || null };
    run(() =>
      refType
        ? callApi(
            updateRefType({
              path: { key: refType.key },
              body: { names, icon, color, visibleToGuests: visible, sortOrder, grouping },
            }),
          )
        : callApi(createRefType({ body: { key, names, icon, color, sortOrder, grouping } })),
    );
  };

  return (
    <Dialog
      title={
        refType
          ? intl.formatMessage({ id: 'types.edit' })
          : intl.formatMessage({ id: 'types.create' })
      }
      isOpen
      onClose={onClose}
    >
      <form
        className={styles.body}
        onSubmit={(event) => {
          event.preventDefault();
          // Portals pass events on to the forms around them.
          event.stopPropagation();
          if (key.trim()) save();
        }}
      >
        <Field
          label={intl.formatMessage({ id: 'types.key' })}
          description={intl.formatMessage({ id: 'types.keyHelp' })}
          value={key}
          onChange={setKey}
          isReadOnly={refType !== undefined}
          // eslint-disable-next-line jsx-a11y/no-autofocus -- what the dialog or the gesture asks for
          autoFocus={refType === undefined}
          maxLength={60}
        />
        {!builtIn && (
          <>
            <Field
              label={intl.formatMessage({ id: 'types.french' })}
              value={french}
              onChange={setFrench}
              maxLength={60}
            />
            <Field
              label={intl.formatMessage({ id: 'types.english' })}
              value={english}
              onChange={setEnglish}
              maxLength={60}
            />
          </>
        )}
        <fieldset className={styles.choices}>
          <legend className={styles.legend}>
            <FormattedMessage id="types.icon" />
          </legend>
          {REF_ICONS.map((name) => (
            <label
              key={name}
              className={styles.swatch}
              title={intl.formatMessage(iconNames[name as IconName])}
            >
              <input
                type="radio"
                name="icon"
                checked={icon === name}
                aria-label={intl.formatMessage(iconNames[name as IconName])}
                onChange={() => {
                  setIcon(name as IconName);
                }}
              />
              <RefIcon icon={name} color={color} />
            </label>
          ))}
        </fieldset>
        <fieldset className={styles.choices}>
          <legend className={styles.legend}>
            <FormattedMessage id="types.color" />
          </legend>
          {REF_COLORS.map((name) => (
            <label
              key={name}
              className={styles.swatch}
              title={intl.formatMessage(colorNames[name])}
            >
              <input
                type="radio"
                name="color"
                checked={color === name}
                aria-label={intl.formatMessage(colorNames[name])}
                onChange={() => {
                  setColor(name);
                }}
              />
              <RefIcon icon={icon} color={name} />
            </label>
          ))}
        </fieldset>
        <SelectField
          label={intl.formatMessage({ id: 'types.sortOrder' })}
          value={sortOrder}
          options={(['ascending', 'descending'] as const).map((value) => ({
            value,
            label: intl.formatMessage(orderNames[value]),
          }))}
          onChange={(value) => {
            setSortOrder(value as SortOrder);
          }}
        />
        <SelectField
          label={intl.formatMessage({ id: 'types.grouping' })}
          value={grouping}
          options={GROUPINGS.map((value) => ({
            value,
            label: intl.formatMessage(groupingNames[value]),
          }))}
          onChange={(value) => {
            setGrouping(value as Grouping);
          }}
        />
        {refType && (
          <label className={styles.row}>
            <input
              type="checkbox"
              checked={visible}
              onChange={(event) => {
                setVisible(event.target.checked);
              }}
            />
            <FormattedMessage id="types.visibleToGuests" />
          </label>
        )}
        {error !== null && <Notice tone="error">{errorMessage(error)}</Notice>}
        {refType && deleting ? (
          <div className={styles.confirm} role="alert">
            <p>
              <FormattedMessage id="types.deleteQuestion" values={{ name: nameOf(refType.key) }} />
            </p>
            <div className={styles.actions}>
              <Button
                // eslint-disable-next-line jsx-a11y/no-autofocus -- what the dialog or the gesture asks for
                autoFocus
                onPress={() => {
                  setDeleting(false);
                }}
              >
                <FormattedMessage id="common.cancel" />
              </Button>
              <Button
                isDisabled={saving}
                onPress={() => {
                  run(() => callApi(deleteRefType({ path: { key: refType.key } })));
                }}
              >
                <FormattedMessage id="types.delete" />
              </Button>
            </div>
          </div>
        ) : (
          <div className={styles.actions}>
            {refType && !builtIn && refType.refCount === 0 && (
              <Button
                onPress={() => {
                  setDeleting(true);
                }}
              >
                <FormattedMessage id="types.delete" />
              </Button>
            )}
            <Button onPress={onClose}>
              <FormattedMessage id="common.cancel" />
            </Button>
            <Button type="submit" variant="primary" isDisabled={saving || !key.trim()}>
              <FormattedMessage id="common.save" />
            </Button>
          </div>
        )}
      </form>
    </Dialog>
  );
}

/** Every type, to change one or add another. */
export function RefTypesDialog({ onClose }: { onClose: () => void }) {
  const intl = useIntl();
  const { refTypes, nameOf } = useRefTypes();
  const [edited, setEdited] = useState<RefType | 'new' | null>(null);
  return (
    <Dialog title={intl.formatMessage({ id: 'types.title' })} isOpen onClose={onClose}>
      <div className={styles.body}>
        <ul className={styles.types}>
          {refTypes.map((type) => (
            <li key={type.key}>
              <RefIcon icon={type.icon} color={type.color} />
              <span className={styles.grow}>{nameOf(type.key)}</span>
              <Button
                variant="quiet"
                aria-label={intl.formatMessage({ id: 'types.editOne' }, { name: nameOf(type.key) })}
                onPress={() => {
                  setEdited(type);
                }}
              >
                <FormattedMessage id="common.edit" />
              </Button>
            </li>
          ))}
        </ul>
        <div className={styles.actions}>
          <Button
            onPress={() => {
              setEdited('new');
            }}
          >
            <FormattedMessage id="types.create" />
          </Button>
        </div>
        {edited !== null && (
          <RefTypeDialog
            refType={edited === 'new' ? undefined : edited}
            onClose={() => {
              setEdited(null);
            }}
          />
        )}
      </div>
    </Dialog>
  );
}
