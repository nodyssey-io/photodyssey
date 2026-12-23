import { useIntl } from 'react-intl';
import { AUTOMATIC, SelectField } from '../../components/SelectField';
import { isLanguage, LANGUAGE_NAMES, LANGUAGES, type Language } from '../../localization/languages';

interface LanguageFieldProps {
  value: Language | null;
  onChange: (language: Language | null) => void;
}

export function LanguageField({ value, onChange }: LanguageFieldProps) {
  const intl = useIntl();
  return (
    <SelectField
      label={intl.formatMessage({ id: 'settings.language' })}
      value={value ?? AUTOMATIC}
      options={[
        { value: AUTOMATIC, label: intl.formatMessage({ id: 'settings.followBrowser' }) },
        ...LANGUAGES.map((language) => ({ value: language, label: LANGUAGE_NAMES[language] })),
      ]}
      onChange={(chosen) => {
        onChange(isLanguage(chosen) ? chosen : null);
      }}
    />
  );
}
