import { Button as AriaButton, type ButtonProps as AriaButtonProps } from 'react-aria-components';
import styles from './Button.module.css';

interface ButtonProps extends Omit<AriaButtonProps, 'className'> {
  variant?: 'default' | 'primary' | 'quiet';
  className?: string | undefined;
}

export function Button({ variant = 'default', className, ...properties }: ButtonProps) {
  return (
    <AriaButton
      {...properties}
      className={[styles.button, variant === 'default' ? undefined : styles[variant], className]
        .filter(Boolean)
        .join(' ')}
    />
  );
}
