import { AUTH, expect, test } from './fixtures';

// A signed-in customer on the site.

test.use({ storageState: AUTH.customer });

test('customers see their dashboard and account pages, but no way into the admin', async ({ page }) => {
    await page.goto('/dashboard');
    await expect(page.getByText('Casey Customer').first()).toBeVisible();
    await expect(page.getByRole('link', { name: /admin/i })).toHaveCount(0);

    await page.goto('/settings/sessions');
    await expect(page.getByText(/this device/i).first()).toBeVisible();
});
