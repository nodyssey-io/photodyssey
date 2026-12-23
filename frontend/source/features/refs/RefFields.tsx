// The fields that place a ref: its type, its name and its parent.

import type { Ref } from 'react';
import { useIntl } from 'react-intl';
import { Button } from '../../components/Button';
import { Field } from '../../components/Field';
import { Icon } from '../../components/Icon';
import { SelectField } from '../../components/SelectField';
import styles from './dialogs.module.css';
import { fullPathName } from './refLabels';
import { RefPicker } from './RefPicker';
import { useRefTypes } from './useRefTypes';

export interface ParentChoice {
  identifier: string;
  /** Its full path, for display. */
  path: string;
}

/** The parent chosen, and what the field says, which may be something not yet chosen. */
export interface ParentValue {
  parent: ParentChoice | null;
  text: string;
}

export const parentValue = (parent: ParentChoice | null): ParentValue => ({
  parent,
  text: parent?.path ?? '',
});

/** Whether something was typed that names no parent yet: saving would ignore it. */
export const parentUnresolved = ({ parent, text }: ParentValue) =>
  text.trim() !== '' && text !== parent?.path;

interface RefFieldsProps {
  refType: string;
  /** The types, in the order to offer them; that of the server by default. */
  typeOrder?: readonly string[];
  name: string;
  parent: ParentValue;
  /** The ref itself, which cannot be its own parent. */
  identifier?: string;
  autoFocus?: boolean;
  nameFirst?: boolean;
  nameInput?: Ref<HTMLInputElement>;
  onType: (refType: string) => void;
  onName: (name: string) => void;
  onParent: (parent: ParentValue) => void;
}

export function RefFields(properties: RefFieldsProps) {
  const { refType, name, parent, identifier, onParent } = properties;
  const intl = useIntl();
  const { refTypes, nameOf } = useRefTypes();
  const keys = properties.typeOrder ?? refTypes.map((type) => type.key);

  const type = (
    <SelectField
      key="type"
      label={intl.formatMessage({ id: 'refForm.type' })}
      value={refType}
      options={keys.map((key) => ({ value: key, label: nameOf(key) }))}
      onChange={properties.onType}
    />
  );
  const named = (
    <Field
      key="name"
      label={intl.formatMessage({ id: 'refForm.name' })}
      value={name}
      onChange={properties.onName}
      // eslint-disable-next-line jsx-a11y/no-autofocus -- what the dialog or the gesture asks for
      autoFocus={properties.autoFocus ?? false}
      maxLength={200}
      inputRef={properties.nameInput}
    />
  );
  return (
    <>
      {properties.nameFirst ? [named, type] : [type, named]}
      <div className={styles.parent}>
        <div className={styles.grow}>
          <RefPicker
            label={intl.formatMessage({ id: 'refForm.parent' })}
            exclude={identifier ? [identifier] : []}
            field={{
              text: parent.text,
              chosen: parent.parent?.path ?? '',
              onText: (text) => {
                // Emptying the field removes the parent.
                onParent({ parent: text === '' ? null : parent.parent, text });
              },
            }}
            onPick={(ref) => {
              onParent(parentValue({ identifier: ref.identifier, path: fullPathName(ref) }));
            }}
          />
        </div>
        {parent.text !== '' && (
          <Button
            variant="quiet"
            aria-label={intl.formatMessage({ id: 'refForm.removeParent' })}
            onPress={() => {
              onParent(parentValue(null));
            }}
          >
            <Icon name="cross" />
          </Button>
        )}
      </div>
    </>
  );
}
