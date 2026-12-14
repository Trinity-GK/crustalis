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

test('the account pages list their own sections first, the modules’ between two-factor and sessions', async ({
    page,
}) => {
    await page.goto('/settings/profile');
    // The settings menu, not the header's account links.
    const menu = page.locator('nav').filter({ has: page.locator('a[href="/settings/sessions"]') });
    const links = await menu
        .locator('a[href^="/settings/"]')
        .evaluateAll((anchors) => anchors.map((anchor) => new URL((anchor as HTMLAnchorElement).href).pathname));

    const at = (href: string) => links.indexOf(href);
    expect(at('/settings/profile')).toBe(0);
    expect(at('/settings/password')).toBe(1);
    expect(at('/settings/two-factor')).toBe(2);
    expect(at('/settings/passkeys')).toBeGreaterThan(at('/settings/two-factor'));
    expect(at('/settings/passkeys')).toBeLessThan(at('/settings/sessions'));
    expect(links.at(-2)).toBe('/settings/sessions');
    expect(links.at(-1)).toBe('/settings/account');
});
