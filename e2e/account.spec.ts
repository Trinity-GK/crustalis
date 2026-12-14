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

test('the account pages keep their own sections in place around the modules’ ones', async ({ page }) => {
    await page.goto('/settings/profile');
    // The settings menu, not the header's account links.
    const menu = page.locator('nav').filter({ has: page.locator('a[href="/settings/sessions"]') });
    const links = await menu
        .locator('a[href^="/settings/"]')
        .evaluateAll((anchors) => anchors.map((anchor) => new URL((anchor as HTMLAnchorElement).href).pathname));

    // Whatever modules add (API tokens, AI assistants…) comes in between.
    expect(links.slice(0, 3)).toEqual(['/settings/profile', '/settings/password', '/settings/two-factor']);
    expect(links.slice(-2)).toEqual(['/settings/sessions', '/settings/account']);
});
