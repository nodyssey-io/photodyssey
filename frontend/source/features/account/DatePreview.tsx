import { today } from '@internationalized/date';
import { useState } from 'react';
import {
  Calendar,
  CalendarCell,
  CalendarGrid,
  Heading,
  type CalendarProps,
  type DateValue,
} from 'react-aria-components';
import { FormattedMessage, useIntl } from 'react-intl';
import { Button } from '../../components/Button';
import { useLocalization } from '../../localization/context';
import type { Weekday } from '../../localization/dates';
import styles from './DatePreview.module.css';
import settingsStyles from './SettingsScreen.module.css';

const CALENDAR_WEEKDAYS: Record<
  Weekday,
  NonNullable<CalendarProps<DateValue>['firstDayOfWeek']>
> = {
  monday: 'mon',
  tuesday: 'tue',
  wednesday: 'wed',
  thursday: 'thu',
  friday: 'fri',
  saturday: 'sat',
  sunday: 'sun',
};

export function DatePreview() {
  const intl = useIntl();
  const { dates } = useLocalization();
  const [date, setDate] = useState(() => today(dates.timeZone));
  const chosen = { year: date.year, month: date.month, day: date.day };

  return (
    <section aria-labelledby="preview-heading">
      <h3 id="preview-heading">
        <FormattedMessage id="settings.preview" />
      </h3>
      <dl className={settingsStyles.preview}>
        <dt>
          <FormattedMessage id="settings.preview.fullDate" />
        </dt>
        <dd>{dates.fullDate(chosen)}</dd>
        <dt>
          <FormattedMessage id="settings.preview.numericDate" />
        </dt>
        <dd>{dates.numericDate(chosen)}</dd>
        <dt>
          <FormattedMessage id="settings.preview.month" />
        </dt>
        <dd>{dates.monthAndYear(chosen)}</dd>
      </dl>
      <Calendar
        aria-label={intl.formatMessage({ id: 'settings.preview.calendar' })}
        className={styles.calendar}
        firstDayOfWeek={CALENDAR_WEEKDAYS[dates.firstDayOfWeek]}
        value={date}
        onChange={(value) => {
          setDate(value);
        }}
      >
        <header className={styles.header}>
          <Button
            slot="previous"
            variant="quiet"
            aria-label={intl.formatMessage({ id: 'settings.preview.previousMonth' })}
          >
            <span aria-hidden="true" className={styles.previous} />
          </Button>
          <Heading className={styles.title} />
          <Button
            slot="next"
            variant="quiet"
            aria-label={intl.formatMessage({ id: 'settings.preview.nextMonth' })}
          >
            <span aria-hidden="true" className={styles.next} />
          </Button>
        </header>
        <CalendarGrid className={styles.grid} weekdayStyle="short">
          {(day) => <CalendarCell date={day} className={styles.cell ?? ''} />}
        </CalendarGrid>
      </Calendar>
    </section>
  );
}
