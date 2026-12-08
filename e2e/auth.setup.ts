import { ADMIN_URL, AUTH, PASSWORD, expect, test as setup } from './fixtures';

// Signs in once per account and saves the session, so tests don't run into the login rate limit.

setup('sign in to the admin panel', async ({ page }) => {
    await page.goto(`${ADMIN_URL}/login`);
    await page.getByLabel('Email').fill('demo-admin@example.test');
    await page.getByLabel('Password').fill(PASSWORD);
    await page.getByRole('button', { name: 'Sign in', exact: true }).click();

    await expect(page).toHaveURL(`${ADMIN_URL}/admin`);
    await page.context().storageState({ path: AUTH.admin });
});

setup('sign in to the site', async ({ page }) => {
    await page.goto('/login');
    await page.getByLabel('Email').fill('demo-customer@example.test');
    await page.getByLabel('Password').fill(PASSWORD);
    await page.getByRole('button', { name: 'Log in' }).click();

    await expect(page).toHaveURL(/\/dashboard$/);
    await page.context().storageState({ path: AUTH.customer });
});
