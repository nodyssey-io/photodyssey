import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useRouter } from '@tanstack/react-router';
import {
  Header,
  Menu,
  MenuItem,
  MenuSection,
  MenuTrigger,
  Popover,
  Separator,
} from 'react-aria-components';
import { FormattedMessage, useIntl } from 'react-intl';
import { Button } from '../../components/Button';
import { Notice } from '../../components/Notice';
import { changeTheme, isTheme, useTheme } from '../../components/theme';
import { signOut } from '../../generated';
import { useErrorMessage } from '../../localization/errorMessages';
import styles from './AccountMenu.module.css';
import { callApi } from './api';
import { sessionQuery } from './session';
import { useThemeOptions } from '../../components/themeOptions';

export function AccountMenu({ displayName }: { displayName: string }) {
  const intl = useIntl();
  const router = useRouter();
  const queryClient = useQueryClient();
  const errorMessage = useErrorMessage();
  const theme = useTheme();
  const themeOptions = useThemeOptions();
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
            <MenuSection
              selectionMode="single"
              disallowEmptySelection
              selectedKeys={[theme]}
              onSelectionChange={(keys) => {
                const [chosen] = keys === 'all' ? [] : keys;
                if (isTheme(chosen)) changeTheme(chosen);
              }}
            >
              <Header className={styles.header}>
                <FormattedMessage id="settings.theme" />
              </Header>
              {themeOptions.map((option) => (
                <MenuItem key={option.value} id={option.value} className={styles.choice ?? ''}>
                  {option.label}
                </MenuItem>
              ))}
            </MenuSection>
            <Separator className={styles.separator} />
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
