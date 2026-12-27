// Corrects the capture date of one or many photos: earlier, later, or another date altogether.

import { CalendarDateTime, getLocalTimeZone, today } from '@internationalized/date';
import { useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { defineMessages, FormattedMessage, useIntl, type MessageDescriptor } from 'react-intl';
import { Button } from '../../components/Button';
import { DateField } from '../../components/DateField';
import { Dialog } from '../../components/Dialog';
import { Field } from '../../components/Field';
import { Notice } from '../../components/Notice';
import type { MediaAction } from '../../generated';
import { useLocalization } from '../../localization/context';
import { parseLocalDateTime } from '../../localization/dates';
import { useErrorMessage } from '../../localization/errorMessages';
import type { AnnotationTarget } from '../refs/annotationCommands';
import styles from '../refs/dialogs.module.css';
import { applyOperation, useOperationState } from '../refs/operations';
import { useAccountIdentifier } from '../refs/useAccount';
import { MAXIMUM_SHIFT_MINUTES, minutesOf } from './captureDate';

type Mode = 'later' | 'earlier' | 'set';

const modeLabels: Record<Mode, MessageDescriptor> = defineMessages({
  later: { id: 'captureDate.later' },
  earlier: { id: 'captureDate.earlier' },
  set: { id: 'captureDate.set' },
});
const MODES: readonly Mode[] = ['later', 'earlier', 'set'];

const EARLIEST = new CalendarDateTime(1000, 1, 1);

function dateOf(value: string | null): CalendarDateTime | null {
  const parts = value ? parseLocalDateTime(value) : null;
  if (!parts) return null;
  const { year, month, day, hour, minute, second } = parts;
  return new CalendarDateTime(year, month, day, hour, minute, second);
}

export function CaptureDateDialog({
  target,
  current,
  onClose,
}: {
  target: AnnotationTarget;
  /** The date of the only photo; null when it has none, or for several. */
  current: string | null;
  onClose: () => void;
}) {
  const intl = useIntl();
  const { numbers } = useLocalization();
  const errorMessage = useErrorMessage();
  const queryClient = useQueryClient();
  const account = useAccountIdentifier();
  const { busy, notice } = useOperationState(account);
  const several = target.count > 1;
  // There is nothing to shift in a photo without a date.
  const modes = several || current ? MODES : MODES.filter((each) => each === 'set');
  const [mode, setMode] = useState<Mode>(modes[0] ?? 'set');
  const [hours, setHours] = useState('');
  const [minutes, setMinutes] = useState('');
  const [date, setDate] = useState(() => dateOf(current));
  const [failed, setFailed] = useState(false);
  const counted = { count: target.count, formattedCount: numbers.integer(target.count) };
  const latest = new CalendarDateTime(today(getLocalTimeZone()).year, 12, 31, 23, 59, 59);

  const action = (): MediaAction | null => {
    if (mode === 'set') {
      const valid = date && date.compare(EARLIEST) >= 0 && date.compare(latest) <= 0;
      return valid ? { kind: 'setDate', date: date.toString() } : null;
    }
    const shift = minutesOf(hours, minutes);
    if (!shift || shift > MAXIMUM_SHIFT_MINUTES) return null;
    return { kind: 'shiftDate', minutes: mode === 'later' ? shift : -shift };
  };
  const applicable = busy ? null : action();

  return (
    <Dialog
      title={intl.formatMessage({ id: 'captureDate.title' }, counted)}
      isOpen
      onClose={onClose}
    >
      <form
        className={styles.body}
        onSubmit={(event) => {
          event.preventDefault();
          if (!applicable) return;
          setFailed(false);
          void applyOperation(queryClient, account, target.selection, applicable).then((done) => {
            if (done) onClose();
            else setFailed(true);
          });
        }}
      >
        {modes.length > 1 && (
          <fieldset className={styles.radios}>
            <legend className="visually-hidden">
              <FormattedMessage id="captureDate.change" />
            </legend>
            {modes.map((each) => (
              <label key={each}>
                <input
                  type="radio"
                  name="mode"
                  checked={mode === each}
                  onChange={() => {
                    setMode(each);
                  }}
                />
                {intl.formatMessage(modeLabels[each])}
              </label>
            ))}
          </fieldset>
        )}
        {mode === 'set' ? (
          <DateField
            label={intl.formatMessage({ id: 'captureDate.date' })}
            value={date}
            onChange={setDate}
            minValue={EARLIEST}
            maxValue={latest}
            granularity="second"
          />
        ) : (
          <div className={styles.row}>
            <Field
              label={intl.formatMessage({ id: 'captureDate.hours' })}
              value={hours}
              onChange={setHours}
              inputMode="numeric"
              maxLength={4}
            />
            <Field
              label={intl.formatMessage({ id: 'captureDate.minutes' })}
              value={minutes}
              onChange={setMinutes}
              inputMode="numeric"
              maxLength={4}
            />
          </div>
        )}
        {several && (
          <p className={styles.muted}>
            {mode === 'set' ? (
              <FormattedMessage id="captureDate.sameForAll" />
            ) : (
              <FormattedMessage id="captureDate.undatedKept" />
            )}
          </p>
        )}
        <p className={styles.muted}>
          <FormattedMessage id="captureDate.fileKept" />
        </p>
        {failed && notice?.kind === 'failed' && (
          <Notice tone="error">{errorMessage(notice.error)}</Notice>
        )}
        <div className={styles.actions}>
          <Button onPress={onClose}>
            <FormattedMessage id="common.cancel" />
          </Button>
          <Button type="submit" variant="primary" isDisabled={!applicable}>
            <FormattedMessage id="bulk.apply" values={counted} />
          </Button>
        </div>
      </form>
    </Dialog>
  );
}
