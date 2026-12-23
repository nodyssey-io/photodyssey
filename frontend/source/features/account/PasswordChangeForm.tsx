import { useMutation } from '@tanstack/react-query';
import { useState, type SyntheticEvent } from 'react';
import { FormattedMessage, useIntl } from 'react-intl';
import { Button } from '../../components/Button';
import { Field } from '../../components/Field';
import { Notice } from '../../components/Notice';
import { changePassword } from '../../generated';
import { MINIMUM_PASSWORD_LENGTH, useErrorMessage } from '../../localization/errorMessages';
import { ApiError, callApi } from './api';
import styles from './SettingsScreen.module.css';

const EMPTY = { current: '', new: '', confirmation: '' };

export function PasswordChangeForm() {
  const intl = useIntl();
  const errorMessage = useErrorMessage();
  const [values, setValues] = useState(EMPTY);
  const [submitted, setSubmitted] = useState(false);
  const change = useMutation({
    mutationFn: () =>
      callApi(
        changePassword({ body: { currentPassword: values.current, newPassword: values.new } }),
      ),
    onSuccess: () => {
      setValues(EMPTY);
      setSubmitted(false);
    },
  });

  // Counted in characters, as the server does, not in UTF-16 units.
  const tooShort = Array.from(values.new).length < MINIMUM_PASSWORD_LENGTH;
  const errors = {
    current: values.current === '' ? intl.formatMessage({ id: 'form.required' }) : undefined,
    new: tooShort ? errorMessage(new ApiError('password_too_short', null, null)) : undefined,
    confirmation:
      values.confirmation !== values.new
        ? intl.formatMessage({ id: 'password.mismatch' })
        : undefined,
  };

  const set = (name: keyof typeof EMPTY) => (value: string) => {
    setValues((previous) => ({ ...previous, [name]: value }));
    if (!change.isIdle && !change.isPending) change.reset();
  };

  const submit = (event: SyntheticEvent) => {
    event.preventDefault();
    setSubmitted(true);
    if (!errors.current && !errors.new && !errors.confirmation && !change.isPending)
      change.mutate();
  };

  return (
    <section className={styles.section} aria-labelledby="password-heading">
      <h2 id="password-heading">
        <FormattedMessage id="password.title" />
      </h2>
      <form className={styles.narrow} onSubmit={submit} noValidate>
        <Field
          label={intl.formatMessage({ id: 'password.current' })}
          type="password"
          autoComplete="current-password"
          value={values.current}
          onChange={set('current')}
          error={submitted ? errors.current : undefined}
        />
        <Field
          label={intl.formatMessage({ id: 'password.new' })}
          description={intl.formatMessage(
            { id: 'password.requirement' },
            { minimum: MINIMUM_PASSWORD_LENGTH },
          )}
          type="password"
          autoComplete="new-password"
          value={values.new}
          onChange={set('new')}
          error={submitted ? errors.new : undefined}
        />
        <Field
          label={intl.formatMessage({ id: 'password.confirmation' })}
          type="password"
          autoComplete="new-password"
          value={values.confirmation}
          onChange={set('confirmation')}
          error={submitted ? errors.confirmation : undefined}
        />
        {change.isError && <Notice tone="error">{errorMessage(change.error)}</Notice>}
        {change.isSuccess && (
          <Notice tone="success">
            <FormattedMessage id="password.changed" />
          </Notice>
        )}
        <Button type="submit" variant="primary" isPending={change.isPending}>
          <FormattedMessage id="password.submit" />
        </Button>
      </form>
    </section>
  );
}
