// The name, the options and the expiry of a link, for a new one and for one that changes.

import { CalendarDate, getLocalTimeZone, today } from '@internationalized/date';
import { Fragment, useId, useState, type ReactNode } from 'react';
import { DateField, DateInput, DateSegment, Label } from 'react-aria-components';
import { FormattedMessage, useIntl } from 'react-intl';
import { Button } from '../../components/Button';
import { Field } from '../../components/Field';
import { Notice } from '../../components/Notice';
import type { ShareLinkChange, ShareOptions } from '../../generated';
import { useLocalization } from '../../localization/context';
import { parseLocalDateTime } from '../../localization/dates';
import { useErrorMessage } from '../../localization/errorMessages';
import { endOfDay, localDateTimeOf } from './expiry';
import { DEFAULT_OPTIONS, OPTION_KEYS, optionLabels } from './options';
import styles from './Sharing.module.css';

interface ShareFormProps {
  initial?: ShareLinkChange | undefined;
  submitLabel: string;
  /** Resolves once done; a rejection is shown under the form. */
  onSubmit: (change: ShareLinkChange) => Promise<unknown>;
  onCancel?: (() => void) | undefined;
  /** Told of each change of the options, for what they show to be asked. */
  onOptions?: ((options: ShareOptions) => void) | undefined;
  /** What the options would show, told before the button that does it. */
  preview?: ReactNode;
  /** Refs with a text that only its option sends, once known. */
  refTextCount?: number | undefined;
  /** False while what the preview tells is not known. */
  ready?: boolean | undefined;
}

function dayOf(instant: string | null | undefined): CalendarDate | null {
  const parts = instant ? parseLocalDateTime(localDateTimeOf(instant)) : null;
  return parts ? new CalendarDate(parts.year, parts.month, parts.day) : null;
}

export function ShareForm(properties: ShareFormProps) {
  const { initial, submitLabel, onSubmit, onCancel } = properties;
  const intl = useIntl();
  const errorMessage = useErrorMessage();
  const { numbers } = useLocalization();
  const refTextsHint = useId();
  const [name, setName] = useState(initial?.name ?? '');
  const [options, setOptions] = useState<ShareOptions>(initial?.options ?? DEFAULT_OPTIONS);
  const [expires, setExpires] = useState(Boolean(initial?.expiresAt));
  const [day, setDay] = useState<CalendarDate | null>(() => dayOf(initial?.expiresAt));
  const [error, setError] = useState<unknown>(null);
  const [busy, setBusy] = useState(false);
  const earliest = today(getLocalTimeZone());
  const dayMissing = expires && (day === null || day.compare(earliest) < 0);
  const ready = !busy && !dayMissing && (properties.ready ?? true);

  return (
    <form
      className={styles.form}
      onSubmit={(event) => {
        event.preventDefault();
        if (!ready) return;
        setBusy(true);
        setError(null);
        const expiresAt = expires && day ? endOfDay(day) : null;
        void onSubmit({ name: name.trim(), options, expiresAt }).then(
          () => {
            setBusy(false);
          },
          (failure: unknown) => {
            setBusy(false);
            setError(failure);
          },
        );
      }}
    >
      <Field
        label={intl.formatMessage({ id: 'sharing.name' })}
        description={intl.formatMessage({ id: 'sharing.nameDescription' })}
        value={name}
        onChange={setName}
        maxLength={200}
      />
      <fieldset className={styles.group}>
        <legend>
          <FormattedMessage id="sharing.options" />
        </legend>
        {OPTION_KEYS.map((key) => {
          const hinted = key === 'includeRefTexts' && properties.refTextCount !== undefined;
          return (
            <Fragment key={key}>
              <label className={styles.choice}>
                <input
                  type="checkbox"
                  checked={options[key]}
                  aria-describedby={hinted ? refTextsHint : undefined}
                  onChange={(event) => {
                    const next = { ...options, [key]: event.target.checked };
                    setOptions(next);
                    properties.onOptions?.(next);
                  }}
                />
                <span>{intl.formatMessage(optionLabels[key])}</span>
              </label>
              {hinted && (
                <p id={refTextsHint} className={styles.hint}>
                  <FormattedMessage
                    id="sharing.refTextsHint"
                    values={{
                      count: properties.refTextCount,
                      formattedCount: numbers.integer(properties.refTextCount ?? 0),
                    }}
                  />
                </p>
              )}
            </Fragment>
          );
        })}
        {options.allowOriginalDownload && (
          <p className={styles.warning} role="note">
            <FormattedMessage id="sharing.originalsWarning" />
          </p>
        )}
      </fieldset>
      <fieldset className={styles.group}>
        <legend>
          <FormattedMessage id="sharing.expiry" />
        </legend>
        <label className={styles.choice}>
          <input
            type="radio"
            name="expiry"
            checked={!expires}
            onChange={() => {
              setExpires(false);
            }}
          />
          <span>
            <FormattedMessage id="sharing.noExpiry" />
          </span>
        </label>
        <label className={styles.choice}>
          <input
            type="radio"
            name="expiry"
            checked={expires}
            onChange={() => {
              setExpires(true);
            }}
          />
          <span>
            <FormattedMessage id="sharing.expiresAfter" />
          </span>
        </label>
        {expires && (
          <DateField
            className={styles.date ?? ''}
            value={day}
            onChange={setDay}
            minValue={earliest}
            granularity="day"
          >
            <Label>
              <FormattedMessage id="sharing.lastDay" />
            </Label>
            <DateInput className={styles.dateInput ?? ''}>
              {(segment) => <DateSegment segment={segment} className={styles.segment ?? ''} />}
            </DateInput>
          </DateField>
        )}
        {expires && day !== null && dayMissing && (
          <p className={styles.warning} role="alert">
            <FormattedMessage id="error.invalidExpiry" />
          </p>
        )}
      </fieldset>
      {properties.preview}
      {error !== null && <Notice tone="error">{errorMessage(error)}</Notice>}
      <div className={styles.actions}>
        {onCancel && (
          <Button onPress={onCancel}>
            <FormattedMessage id="common.cancel" />
          </Button>
        )}
        <Button type="submit" variant="primary" isDisabled={!ready}>
          {submitLabel}
        </Button>
      </div>
    </form>
  );
}
