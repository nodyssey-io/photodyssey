// The fields that place a ref: its type, its name and its parent.

import { useState } from 'react';
import { FormattedMessage, useIntl } from 'react-intl';
import { Button } from '../../components/Button';
import { Field } from '../../components/Field';
import { SelectField } from '../../components/SelectField';
import styles from './dialogs.module.css';
import { RefPicker } from './RefPicker';
import { useRefTypes } from './useRefTypes';

export interface ParentChoice {
  identifier: string;
  /** Its full path, for display. */
  path: string;
}

interface RefFieldsProps {
  refType: string;
  name: string;
  parent: ParentChoice | null;
  /** The ref itself, which cannot be its own parent. */
  identifier?: string;
  autoFocus?: boolean;
  onType: (refType: string) => void;
  onName: (name: string) => void;
  onParent: (parent: ParentChoice | null) => void;
}

export function RefFields(properties: RefFieldsProps) {
  const { refType, name, parent, identifier, onParent } = properties;
  const intl = useIntl();
  const { refTypes, nameOf } = useRefTypes();
  const [choosing, setChoosing] = useState(false);
  return (
    <>
      <SelectField
        label={intl.formatMessage({ id: 'refForm.type' })}
        value={refType}
        options={refTypes.map((type) => ({ value: type.key, label: nameOf(type.key) }))}
        onChange={properties.onType}
      />
      <Field
        label={intl.formatMessage({ id: 'refForm.name' })}
        value={name}
        onChange={properties.onName}
        // eslint-disable-next-line jsx-a11y/no-autofocus -- what the dialog or the gesture asks for
        autoFocus={properties.autoFocus ?? false}
        maxLength={200}
      />
      {choosing ? (
        <RefPicker
          label={intl.formatMessage({ id: 'refForm.parent' })}
          // eslint-disable-next-line jsx-a11y/no-autofocus -- what the dialog or the gesture asks for
          autoFocus
          exclude={identifier ? [identifier] : []}
          onPick={(ref) => {
            onParent({
              identifier: ref.identifier,
              path: [...ref.ancestors, ref].map((each) => each.name).join(' / '),
            });
            setChoosing(false);
          }}
        />
      ) : (
        <div className={styles.row}>
          <span className={styles.grow}>
            {parent ? (
              <FormattedMessage id="refForm.parentIs" values={{ path: parent.path }} />
            ) : (
              <FormattedMessage id="refForm.noParent" />
            )}
          </span>
          <Button
            onPress={() => {
              setChoosing(true);
            }}
          >
            <FormattedMessage id="refForm.chooseParent" />
          </Button>
          {parent && (
            <Button
              onPress={() => {
                onParent(null);
              }}
            >
              <FormattedMessage id="refForm.removeParent" />
            </Button>
          )}
        </div>
      )}
    </>
  );
}
