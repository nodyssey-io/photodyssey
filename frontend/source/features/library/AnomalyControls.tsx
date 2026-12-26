// Whether photos missing an annotation are flagged, and how easily.

import { ToggleButton } from 'react-aria-components';
import { useIntl } from 'react-intl';
import button from '../../components/Button.module.css';
import { Icon } from '../../components/Icon';
import { useLocalization } from '../../localization/context';
import styles from './AnomalyControls.module.css';
import { ANOMALY_THRESHOLD } from './layoutPreferences';

interface AnomalyControlsProps {
  enabled: boolean;
  threshold: number;
  /** The sensitivity is not offered where there is no room for it. */
  narrow: boolean;
  onChange: (changes: { anomalies?: boolean; anomalyThreshold?: number }) => void;
}

export function AnomalyControls({ enabled, threshold, narrow, onChange }: AnomalyControlsProps) {
  const intl = useIntl();
  const { numbers } = useLocalization();
  const { minimum, maximum, step } = ANOMALY_THRESHOLD;
  const name = intl.formatMessage({ id: 'anomalies.flag' });
  const rule = intl.formatMessage(
    { id: 'anomalies.rule' },
    { percentage: numbers.integer(threshold) },
  );
  return (
    <>
      <ToggleButton
        className={`${button.button ?? ''} ${button.quiet ?? ''} ${styles.toggle ?? ''}`}
        aria-label={name}
        isSelected={enabled}
        onChange={(anomalies) => {
          onChange({ anomalies });
        }}
      >
        <span title={name}>
          <Icon name="warning" />
        </span>
      </ToggleButton>
      {enabled && !narrow && (
        // Further right is more sensitive: a smaller part of the view is then enough.
        <input
          type="range"
          className={styles.sensitivity}
          min={minimum}
          max={maximum}
          step={step}
          value={minimum + maximum - threshold}
          aria-label={intl.formatMessage({ id: 'anomalies.sensitivity' })}
          aria-valuetext={rule}
          title={rule}
          onChange={(event) => {
            onChange({ anomalyThreshold: minimum + maximum - Number(event.target.value) });
          }}
        />
      )}
    </>
  );
}
