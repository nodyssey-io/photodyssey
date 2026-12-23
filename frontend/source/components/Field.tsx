import type { Ref } from 'react';
import {
  FieldError,
  Input,
  Label,
  Text,
  TextField,
  type TextFieldProps,
} from 'react-aria-components';
import styles from './Field.module.css';

interface FieldProps extends Omit<TextFieldProps, 'className' | 'children' | 'isInvalid'> {
  label: string;
  description?: string;
  error?: string | undefined;
  inputAutoCapitalize?: string;
  inputRef?: Ref<HTMLInputElement> | undefined;
}

export function Field({
  label,
  description,
  error,
  inputAutoCapitalize,
  inputRef,
  ...properties
}: FieldProps) {
  return (
    <TextField {...properties} isInvalid={error !== undefined} className={styles.field ?? ''}>
      <Label className={styles.label}>{label}</Label>
      <Input ref={inputRef} className={styles.input ?? ''} autoCapitalize={inputAutoCapitalize} />
      {description !== undefined && (
        <Text slot="description" className={styles.description}>
          {description}
        </Text>
      )}
      <FieldError className={styles.error ?? ''}>{error}</FieldError>
    </TextField>
  );
}
