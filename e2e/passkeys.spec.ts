import { ADMIN_URL, PASSWORD, expect, settled, test } from './fixtures';

// A passkey from start to finish, with Chrome's virtual authenticator standing in for a phone or
// security key. Runs on the admin service: browsers only allow passkeys on a domain name
// (localhost), not on an IP address like the site's 127.0.0.1.

test('staff can add a passkey and sign in with it', async ({ page }) => {
    const cdp = await page.context().newCDPSession(page);
    await cdp.send('WebAuthn.enable');
    await cdp.send('WebAuthn.addVirtualAuthenticator', {
        options: {
            protocol: 'ctap2',
            transport: 'internal',
            hasResidentKey: true,
            hasUserVerification: true,
            isUserVerified: true,
            automaticPresenceSimulation: true,
        },
    });

    await page.goto(`${ADMIN_URL}/login`);
    await page.getByLabel('Email').fill('demo-admin@example.test');
    await page.getByLabel('Password').fill(PASSWORD);
    await page.getByRole('button', { name: 'Sign in', exact: true }).click();
    await expect(page).toHaveURL(`${ADMIN_URL}/admin`);
    await settled(page);

    await page.goto(`${ADMIN_URL}/settings/passkeys`);
    await page.getByLabel('Password').fill(PASSWORD);
    await page.getByRole('button', { name: 'Confirm' }).click();
    await expect(page).toHaveURL(`${ADMIN_URL}/settings/passkeys`);

    await page.getByLabel('Name').fill('E2E security key');
    await page.getByRole('button', { name: 'Add a passkey' }).click();
    await expect(page.getByText('E2E security key')).toBeVisible();
    await expect(page.getByText('Never used')).toBeVisible();

    await page.context().clearCookies();
    await page.goto(`${ADMIN_URL}/login`);
    await page.getByRole('button', { name: 'Sign in with a passkey' }).click();
    await expect(page).toHaveURL(`${ADMIN_URL}/admin`);
    await settled(page);

    await page.goto(`${ADMIN_URL}/settings/passkeys`);
    await page.getByLabel('Password').fill(PASSWORD);
    await page.getByRole('button', { name: 'Confirm' }).click();
    await expect(page).toHaveURL(`${ADMIN_URL}/settings/passkeys`);
    await expect(page.getByText(/Last used/)).toBeVisible();
});
