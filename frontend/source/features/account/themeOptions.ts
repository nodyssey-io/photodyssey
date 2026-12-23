import { useIntl } from 'react-intl';
import type { Theme } from '../../components/theme';

/** The themes and their names, for every place that offers the choice. */
export function useThemeOptions(): { value: Theme; label: string }[] {
  const intl = useIntl();
  return [
    { value: 'system', label: intl.formatMessage({ id: 'settings.theme.system' }) },
    { value: 'light', label: intl.formatMessage({ id: 'settings.theme.light' }) },
    { value: 'dark', label: intl.formatMessage({ id: 'settings.theme.dark' }) },
  ];
}
