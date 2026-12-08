import { ADMIN_URL, AUTH, expect, test } from './fixtures';

// The admin panel, signed in as the demo admin, and what its changes do to the public site.

test.use({ storageState: AUTH.admin });

test('a new page goes live on the site when published', async ({ page }) => {
    await page.goto(`${ADMIN_URL}/admin/pages`);
    await page.getByRole('link', { name: 'New page' }).click();

    await page.getByLabel('Title').fill('Opening hours');
    await expect(page.getByLabel('Slug')).toHaveValue('opening-hours');
    await page.getByLabel('Body').fill('We are open **every day** from nine.');
    await page.getByRole('combobox', { name: 'Status' }).click();
    await page.getByRole('option', { name: 'Published' }).click();
    await page.getByRole('button', { name: 'Create page' }).click();

    await expect(page.getByText('Page created.', { exact: true })).toBeVisible();

    await page.goto('/pages/opening-hours');
    await expect(page.getByRole('heading', { level: 1, name: 'Opening hours' })).toBeVisible();
    await expect(page.locator('strong', { hasText: 'every day' })).toBeVisible();
});

test('a link added to the main menu shows in the site header', async ({ page }) => {
    await page.goto(`${ADMIN_URL}/admin/menus`);

    await page.getByRole('radio', { name: 'Link' }).check();
    await page.getByRole('textbox', { name: 'Link' }).fill('/search');
    await page.getByLabel('Label', { exact: true }).fill('Find');
    await page.getByRole('button', { name: 'Add item' }).click();
    await expect(page.getByText('Menu item added.', { exact: true })).toBeVisible();

    await page.goto('/');
    await expect(page.getByRole('navigation').first().getByRole('link', { name: 'Find' })).toBeVisible();
});

test('settings saved in the admin change the site', async ({ page }) => {
    await page.goto(`${ADMIN_URL}/admin/settings`);

    await page.getByLabel('Tagline').fill('Fresh from the browser tests');
    await page.getByRole('button', { name: 'Save settings' }).click();
    await expect(page.getByText('Settings saved.', { exact: true })).toBeVisible();

    await page.goto('/');
    await expect(page.getByText('Fresh from the browser tests')).toBeVisible();
});
