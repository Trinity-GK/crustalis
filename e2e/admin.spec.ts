import { ADMIN_URL, AUTH, PASSWORD, expect, test } from './fixtures';

// The admin panel, signed in as the demo admin, and what its changes do to the public site.

test.use({ storageState: AUTH.admin });

test('a new page goes live on the site when published', async ({ page }) => {
    await page.goto(`${ADMIN_URL}/admin/pages`);
    await page.getByRole('link', { name: 'New page' }).click();

    await page.getByLabel(/^Title\*?$/).fill('Opening hours');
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

test('a third-party script loads only after the visitor agrees', async ({ page }) => {
    // Stand-in for the analytics service, so nothing leaves the machine.
    await page.route('https://stats.example.com/**', (route) =>
        route.fulfill({ contentType: 'text/javascript', body: 'window.statsLoaded = true;' }),
    );

    // Adding and removing scripts are sensitive actions.
    await page.goto(`${ADMIN_URL}/confirm-password`);
    await page.getByLabel('Password').fill(PASSWORD);
    await page.getByRole('button', { name: 'Confirm' }).click();
    await expect(page).not.toHaveURL(/confirm-password/);

    await page.goto(`${ADMIN_URL}/admin/scripts/create`);
    await page.getByLabel('Name').fill('Stats');
    await page.getByLabel('Script address').fill('https://stats.example.com/script.js');
    await page.getByRole('button', { name: 'Add script' }).click();
    await expect(page.getByText('Script added. Visitors are asked before it loads.', { exact: true })).toBeVisible();

    await page.goto('/');
    const banner = page.getByRole('dialog', { name: 'Your privacy' });
    await expect(banner).toContainText('Stats');
    await banner.getByRole('button', { name: 'Reject all' }).click();
    await expect(banner).toBeHidden();
    await page.reload();
    await expect(banner).toBeHidden();
    expect(await page.evaluate(() => 'statsLoaded' in window)).toBe(false);

    await page.getByRole('button', { name: 'Privacy choices' }).click();
    await banner.getByRole('button', { name: 'Accept all' }).click();
    await page.waitForFunction(() => 'statsLoaded' in window);

    // Removed again, so later tests see no banner.
    await page.goto(`${ADMIN_URL}/admin/scripts`);
    await page.getByRole('button', { name: 'Delete' }).click();
    await page.getByRole('dialog').getByRole('button', { name: 'Delete' }).click();
    await expect(page.getByText('Script removed.', { exact: true })).toBeVisible();
});

test('an email provider is set up in the admin and handed back to the server', async ({ page }) => {
    await page.goto(`${ADMIN_URL}/confirm-password`);
    await page.getByLabel('Password').fill(PASSWORD);
    await page.getByRole('button', { name: 'Confirm' }).click();
    await expect(page).not.toHaveURL(/confirm-password/);

    await page.goto(`${ADMIN_URL}/admin/settings/email`);
    await expect(page.getByText('Right now emails are only written to the log')).toBeVisible();

    await page.getByRole('combobox', { name: 'Provider' }).click();
    await page.getByRole('option', { name: 'SMTP server' }).click();
    await page.getByLabel(/^Server/).fill('smtp.example.com');
    await page.getByLabel('User name').fill('mailer');
    await page.getByLabel('Password').fill('not-a-real-password');
    await page.getByRole('button', { name: 'Save settings' }).click();
    await expect(
        page.getByText('Email settings saved. Send a test email to check them.', { exact: true }),
    ).toBeVisible();
    await expect(page.getByText('Saved. Leave empty to keep it.')).toBeVisible();

    // Back to .env, so later tests send as before.
    page.once('dialog', (dialog) => dialog.accept());
    await page.getByRole('button', { name: "Use the server's settings" }).click();
    await expect(page.getByText("Email goes out as the server's settings say again.", { exact: true })).toBeVisible();
    await expect(page.getByText('Right now emails are only written to the log')).toBeVisible();
});

test("the accounts module's screens are in the sidebar and the command palette", async ({ page }) => {
    await page.goto(`${ADMIN_URL}/admin`);
    const sidebar = page.getByRole('navigation').first();
    await expect(sidebar.getByRole('link', { name: 'Roles' })).toBeVisible();
    await sidebar.getByRole('link', { name: 'Users' }).click();
    await expect(page).toHaveURL(/\/admin\/users$/);
    await expect(page.getByRole('cell', { name: 'demo-admin@example.test' })).toBeVisible();

    await page.keyboard.press('ControlOrMeta+k');
    const palette = page.getByRole('dialog', { name: 'Search…' });
    await palette.getByRole('textbox').fill('Add user');
    await palette.getByRole('option', { name: 'Add user' }).click();
    // Adding someone asks for the password again first.
    await expect(page).toHaveURL(/\/(confirm-password|admin\/users\/create)/);
});

test('a new address for the bookings calendar ends the old one', async ({ page, request }) => {
    await page.goto(`${ADMIN_URL}/admin/bookings`);
    const address = page
        .locator('input[readonly]')
        .filter({ hasNot: page.locator('[disabled]') })
        .last();
    const old = await address.inputValue();
    expect(old).toContain('/bookings/calendar.ics?k=');
    expect((await request.get(old)).status()).toBe(200);

    page.once('dialog', (dialog) => dialog.accept());
    await page.getByRole('button', { name: 'Make a new address' }).click();
    await expect(
        page.getByText('The calendar has a new address. The old one no longer works.', { exact: true }),
    ).toBeVisible();

    await expect(address).not.toHaveValue(old);
    const renewed = await address.inputValue();
    expect((await request.get(renewed)).status()).toBe(200);
    expect((await request.get(old)).status()).toBe(403);
});
