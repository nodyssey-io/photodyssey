import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useRouter } from '@tanstack/react-router';
import { useState, type SyntheticEvent } from 'react';
import { FormattedMessage, useIntl } from 'react-intl';
import { Button } from '../../components/Button';
import { CenteredPage } from '../../components/CenteredPage';
import { Field } from '../../components/Field';
import { Notice } from '../../components/Notice';
import { listIdentityProviders, signInWithPassword } from '../../generated';
import { useDocumentTitle, useLocalization } from '../../localization/context';
import { useErrorMessage } from '../../localization/errorMessages';
import { callApi } from './api';
import { LanguageField } from '../../localization/LanguageField';
import { sessionQuery } from './session';

export function SignInScreen({ redirectPath }: { redirectPath: string }) {
  useDocumentTitle({ id: 'signIn.title' });
  const errorMessage = useErrorMessage();
  const { settings, changeStoredSettings } = useLocalization();
  const providers = useQuery({
    queryKey: ['identityProviders'],
    queryFn: () => callApi(listIdentityProviders()),
  });
  const passwordEnabled = providers.data?.identityProviders
    // A newer server may list kinds that this application does not know.
    .map(({ kind }): string => kind)
    .includes('password');

  return (
    <CenteredPage>
      <h1>
        <FormattedMessage id="signIn.title" />
      </h1>
      {providers.isPending && (
        <p role="status">
          <FormattedMessage id="common.loading" />
        </p>
      )}
      {providers.isError && (
        <>
          <Notice tone="error">{errorMessage(providers.error)}</Notice>
          <Button onPress={() => void providers.refetch()}>
            <FormattedMessage id="common.retry" />
          </Button>
        </>
      )}
      {passwordEnabled === true && <PasswordSignInForm redirectPath={redirectPath} />}
      {passwordEnabled === false && (
        <Notice tone="error">
          <FormattedMessage id="signIn.unavailable" />
        </Notice>
      )}
      <LanguageField
        value={settings.language}
        onChange={(language) => {
          changeStoredSettings({ language });
        }}
      />
    </CenteredPage>
  );
}

function PasswordSignInForm({ redirectPath }: { redirectPath: string }) {
  const intl = useIntl();
  const router = useRouter();
  const queryClient = useQueryClient();
  const errorMessage = useErrorMessage();
  const [username, setUsername] = useState('');
  const [password, setPassword] = useState('');
  const [submitted, setSubmitted] = useState(false);
  const signIn = useMutation({
    mutationFn: () => callApi(signInWithPassword({ body: { username, password } })),
    onSuccess: (session) => {
      queryClient.setQueryData(sessionQuery.queryKey, session);
      router.history.push(redirectPath);
    },
  });

  const requiredError = (value: string) =>
    submitted && value === '' ? intl.formatMessage({ id: 'form.required' }) : undefined;

  const submit = (event: SyntheticEvent) => {
    event.preventDefault();
    setSubmitted(true);
    if (username !== '' && password !== '' && !signIn.isPending) signIn.mutate();
  };

  return (
    <form onSubmit={submit} noValidate>
      <Field
        label={intl.formatMessage({ id: 'signIn.username' })}
        name="username"
        autoComplete="username"
        inputAutoCapitalize="none"
        value={username}
        onChange={setUsername}
        error={requiredError(username)}
      />
      <Field
        label={intl.formatMessage({ id: 'signIn.password' })}
        name="password"
        type="password"
        autoComplete="current-password"
        value={password}
        onChange={setPassword}
        error={requiredError(password)}
      />
      {signIn.isError && <Notice tone="error">{errorMessage(signIn.error)}</Notice>}
      <Button type="submit" variant="primary" isPending={signIn.isPending}>
        <FormattedMessage id="signIn.submit" />
      </Button>
    </form>
  );
}
