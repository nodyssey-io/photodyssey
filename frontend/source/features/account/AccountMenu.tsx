import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useRouter } from '@tanstack/react-router';
import { Menu, MenuItem, MenuTrigger, Popover } from 'react-aria-components';
import { FormattedMessage, useIntl } from 'react-intl';
import { Button } from '../../components/Button';
import { Notice } from '../../components/Notice';
import { signOut } from '../../generated';
import { useErrorMessage } from '../../localization/errorMessages';
import styles from './AccountMenu.module.css';
import { callApi } from './api';
import { sessionQuery } from './session';

export function AccountMenu({ displayName }: { displayName: string }) {
  const intl = useIntl();
  const router = useRouter();
  const queryClient = useQueryClient();
  const errorMessage = useErrorMessage();
  const signOutMutation = useMutation({
    mutationFn: () => callApi(signOut()),
    onSuccess: () => {
      queryClient.setQueryData(sessionQuery.queryKey, null);
      void router.navigate({ to: '/sign-in' });
    },
  });

  return (
    <div className={styles.account}>
      {signOutMutation.isError && (
        <Notice tone="error">
          <FormattedMessage
            id="account.signOutFailed"
            values={{ reason: errorMessage(signOutMutation.error) }}
          />
        </Notice>
      )}
      <MenuTrigger>
        <Button
          variant="quiet"
          className={styles.trigger}
          aria-label={intl.formatMessage({ id: 'account.menu' }, { name: displayName })}
        >
          {displayName}
        </Button>
        <Popover className={styles.popover} placement="bottom end">
          <Menu className={styles.menu}>
            <MenuItem
              className={styles.item}
              onAction={() => void router.navigate({ to: '/settings' })}
            >
              <FormattedMessage id="account.settings" />
            </MenuItem>
            <MenuItem
              className={styles.item}
              onAction={() => {
                signOutMutation.mutate();
              }}
            >
              <FormattedMessage id="account.signOut" />
            </MenuItem>
          </Menu>
        </Popover>
      </MenuTrigger>
    </div>
  );
}
