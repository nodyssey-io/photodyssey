import { Link, useRouter, type ErrorComponentProps } from '@tanstack/react-router';
import { FormattedMessage } from 'react-intl';
import { Button } from '../components/Button';
import { CenteredPage } from '../components/CenteredPage';
import { Notice } from '../components/Notice';
import { useDocumentTitle } from '../localization/context';
import { useErrorMessage } from '../localization/errorMessages';

export function LoadingScreen() {
  return (
    <CenteredPage>
      <p role="status">
        <FormattedMessage id="common.loading" />
      </p>
    </CenteredPage>
  );
}

export function NotFoundScreen() {
  useDocumentTitle({ id: 'notFound.title' });
  return (
    <CenteredPage>
      <h1>
        <FormattedMessage id="notFound.title" />
      </h1>
      <p>
        <FormattedMessage id="notFound.explanation" />
      </p>
      <p>
        <Link to="/">
          <FormattedMessage id="common.backHome" />
        </Link>
      </p>
    </CenteredPage>
  );
}

export function ErrorScreen({ error, reset }: ErrorComponentProps) {
  const router = useRouter();
  const errorMessage = useErrorMessage();
  useDocumentTitle({ id: 'unexpectedError.title' });
  return (
    <CenteredPage>
      <h1>
        <FormattedMessage id="unexpectedError.title" />
      </h1>
      <Notice tone="error">{errorMessage(error)}</Notice>
      <Button
        onPress={() => {
          reset();
          void router.invalidate();
        }}
      >
        <FormattedMessage id="common.retry" />
      </Button>
    </CenteredPage>
  );
}
