// Narrows the view to the photos whose original is found nowhere.

import { ToggleButton } from 'react-aria-components';
import { useIntl } from 'react-intl';
import button from '../../components/Button.module.css';
import { Icon } from '../../components/Icon';
import styles from './AnomalyControls.module.css';

interface MissingToggleProps {
  enabled: boolean;
  onChange: (enabled: boolean) => void;
}

export function MissingToggle({ enabled, onChange }: MissingToggleProps) {
  const intl = useIntl();
  const name = intl.formatMessage({ id: 'library.onlyMissing' });
  return (
    <ToggleButton
      className={`${button.button ?? ''} ${button.quiet ?? ''} ${styles.toggle ?? ''}`}
      aria-label={name}
      isSelected={enabled}
      onChange={onChange}
    >
      <span title={name}>
        <Icon name="missing" />
      </span>
    </ToggleButton>
  );
}
