import {
  choose,
  expect,
  expectNoHorizontalScrolling,
  heading,
  message,
  signIn,
  test,
} from './fixtures';
import { DISPLAY_NAME } from './server';

test('a deep link goes through sign-in and back, then signing out', async ({ page, language }) => {
  const response = await page.goto('/settings');
  expect(response?.headers()['content-security-policy']).toContain("style-src 'self';");
  await expect(heading(page, language, 'signIn.title')).toBeVisible();
  await expect(page).toHaveURL(/\/sign-in\?redirect=%2Fsettings$/);
  await expect(page.locator('html')).toHaveAttribute('lang', language);

  await signIn(page, language, 'not the password');
  await expect(page.getByRole('alert')).toHaveText(message(language, 'error.invalidCredentials'));
  await expectNoHorizontalScrolling(page);

  await signIn(page, language);
  await expect(heading(page, language, 'settings.title')).toBeVisible();
  await expect(page).toHaveURL(/\/settings$/);

  const accountMenu = message(language, 'account.menu').replace('{name}', DISPLAY_NAME);
  await page.getByRole('button', { name: accountMenu }).click();
  await page.getByRole('menuitem', { name: message(language, 'account.signOut') }).click();
  await expect(heading(page, language, 'signIn.title')).toBeVisible();
  await expect(page).toHaveURL(/\/sign-in$/);

  await page.goto('/');
  await expect(heading(page, language, 'signIn.title')).toBeVisible();
});

test('settings apply at once and are still there after a reload', async ({ page, language }) => {
  const other = language === 'fr' ? 'en' : 'fr';
  await page.goto('/');
  await signIn(page, language);
  await expect(page.getByText(message(language, 'library.empty'))).toBeVisible();
  await page.goto('/settings');

  const saved = () =>
    page.waitForResponse(
      (response) => response.url().endsWith('/account/preferences') && response.ok(),
    );
  const firstWeekday = page.getByRole('grid').locator('th').first();

  let response = saved();
  await choose(page, language, 'settings.language', other);
  await response;
  await expect(heading(page, other, 'settings.title')).toBeVisible();

  response = saved();
  await choose(page, other, 'settings.regionalFormat', 'en-US');
  await response;
  await expect(firstWeekday).toHaveText(other === 'fr' ? 'dim.' : 'Sun');

  response = saved();
  await choose(page, other, 'settings.firstDayOfWeek', 'saturday');
  await response;

  await page.reload();
  await expect(heading(page, other, 'settings.title')).toBeVisible();
  await expect(page.locator('html')).toHaveAttribute('lang', other);
  await expect(firstWeekday).toHaveText(other === 'fr' ? 'sam.' : 'Sat');
  await expectNoHorizontalScrolling(page);
});

test('the language chosen before signing in stays, until following the browser', async ({
  page,
  language,
}) => {
  const other = language === 'fr' ? 'en' : 'fr';
  await page.goto('/sign-in');
  await choose(page, language, 'settings.language', other);
  await expect(heading(page, other, 'signIn.title')).toBeVisible();

  await signIn(page, other);
  await expect(page.getByText(message(other, 'library.empty'))).toBeVisible();
  await expect(page).toHaveTitle(new RegExp(message(other, 'library.title')));

  await page.goto('/settings');
  const saved = page.waitForResponse((response) => response.url().endsWith('/preferences'));
  await choose(page, other, 'settings.language', 'automatic');
  await saved;
  await expect(heading(page, language, 'settings.title')).toBeVisible();
  await page.reload();
  await expect(heading(page, language, 'settings.title')).toBeVisible();
});

test('changing the password ends the other sessions', async ({
  page,
  language,
  openOtherBrowser,
}) => {
  const newPassword = 'staple battery horse';
  const otherPage = await openOtherBrowser();
  for (const browserPage of [page, otherPage]) {
    await browserPage.goto('/settings');
    await signIn(browserPage, language);
    await expect(heading(browserPage, language, 'settings.title')).toBeVisible();
  }

  const current = page.getByLabel(message(language, 'password.current'));
  await current.fill('not the password');
  await page.getByLabel(message(language, 'password.new'), { exact: true }).fill(newPassword);
  await page.getByLabel(message(language, 'password.confirmation')).fill(newPassword);
  const submit = page.getByRole('button', { name: message(language, 'password.submit') });
  await submit.click();
  await expect(page.getByRole('alert')).toHaveText(
    message(language, 'error.invalidCurrentPassword'),
  );
  await current.fill('correct horse battery');
  await submit.click();
  await expect(page.getByText(message(language, 'password.changed'))).toBeVisible();

  await otherPage.reload();
  await expect(heading(otherPage, language, 'signIn.title')).toBeVisible();
  await page.reload();
  await expect(heading(page, language, 'settings.title')).toBeVisible();

  await signIn(otherPage, language);
  await expect(otherPage.getByRole('alert')).toBeVisible();
  await signIn(otherPage, language, newPassword);
  await expect(heading(otherPage, language, 'settings.title')).toBeVisible();
});
