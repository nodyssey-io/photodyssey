import { useIntl } from 'react-intl';
import type { PhotoInformation } from './layoutPreferences';

/** The modes and their names, for every place that names or offers them. */
export function usePhotoInformationOptions(): { value: PhotoInformation; label: string }[] {
  const intl = useIntl();
  return [
    { value: 'refs', label: intl.formatMessage({ id: 'settings.photoInformation.refs' }) },
    { value: 'full', label: intl.formatMessage({ id: 'settings.photoInformation.full' }) },
    { value: 'none', label: intl.formatMessage({ id: 'settings.photoInformation.none' }) },
  ];
}
