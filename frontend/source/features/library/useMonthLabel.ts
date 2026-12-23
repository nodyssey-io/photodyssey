import { useCallback } from 'react';
import { useIntl } from 'react-intl';
import { useLocalization } from '../../localization/context';

/** The heading of a month of the timeline, "July 2026" or "Undated". */
export function useMonthLabel(): (month: string) => string {
  const intl = useIntl();
  const { dates } = useLocalization();
  return useCallback(
    (month: string) => {
      if (month === 'undated') return intl.formatMessage({ id: 'library.undated' });
      const [year, number] = month.split('-').map(Number);
      return dates.monthAndYear({ year: year ?? 0, month: number ?? 1 });
    },
    [intl, dates],
  );
}
