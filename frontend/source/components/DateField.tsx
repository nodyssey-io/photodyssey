import {
  DateField as AriaDateField,
  DateInput,
  DateSegment,
  Label,
  type DateFieldProps,
  type DateValue,
} from 'react-aria-components';
import styles from './DateField.module.css';

interface Properties<T extends DateValue> extends Omit<
  DateFieldProps<T>,
  'className' | 'children'
> {
  label: string;
}

/** A date typed part by part, in the order of the locale. */
export function DateField<T extends DateValue>({ label, ...properties }: Properties<T>) {
  return (
    <AriaDateField {...properties} className={styles.field ?? ''}>
      <Label>{label}</Label>
      <DateInput className={styles.input ?? ''}>
        {(segment) => <DateSegment segment={segment} className={styles.segment ?? ''} />}
      </DateInput>
    </AriaDateField>
  );
}
