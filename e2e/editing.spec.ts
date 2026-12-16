import type { Page } from '@playwright/test';
import { ADMIN_URL, AUTH, PASSWORD, expect, settled, test } from './fixtures';

test.use({ storageState: AUTH.admin });

test('a save over a newer version is refused and keeps the text', async ({ browser, page }) => {
    await page.goto(`${ADMIN_URL}/admin/pages`);
    await page.getByRole('link', { name: 'New page' }).click();
    await page.getByRole('textbox', { name: /^Title\*?$/ }).fill('Edited twice');
    await write(page, 'First version.');
    await page.getByRole('button', { name: 'Create page', exact: true }).click();
    await expect(page.getByText('Page created.', { exact: true })).toBeVisible();
    // A new page opens in its editor.
    await expect(page).toHaveURL(/\/admin\/pages\/\d+\/edit$/);
    const editUrl = page.url();

    // The same editor, signed in on another device, saves first. (Not a second tab of this browser:
    // two tabs share one session, and the other tab's requests could overwrite this one's refusal.)
    const other = await (await browser.newContext({ storageState: { cookies: [], origins: [] } })).newPage();
    await other.goto(`${ADMIN_URL}/login`);
    await other.getByLabel('Email').fill('demo-admin@example.test');
    await other.getByLabel('Password').fill(PASSWORD);
    await other.getByRole('button', { name: 'Sign in', exact: true }).click();
    await expect(other).toHaveURL(`${ADMIN_URL}/admin`);
    await other.goto(editUrl);
    await write(other, 'Saved from the other tab.');
    await other.getByRole('button', { name: 'Save', exact: true }).click();
    await expect(other.getByText('Page saved.', { exact: true })).toBeVisible();

    await write(page, 'My unsaved text.');
    await page.getByRole('button', { name: 'Save', exact: true }).click();

    await expect(page.locator('[data-test="save-conflict"]')).toContainText('Someone else saved this page');
    await expect(page.getByRole('textbox', { name: /^Body\*?$/ })).toHaveValue('My unsaved text.');
    await other.context().close();
});

/**
 * Types the body, then waits for the checks that typing starts: the Checks panel's, a moment after
 * the last keystroke, and the field's own when it's left. Saving while one is still running would
 * send both at once, and the session saved last wins: the save's toast or refusal could be lost
 * (see `settled`).
 */
async function write(page: Page, body: string): Promise<void> {
    const checked = page.waitForResponse((response) => response.url().endsWith('/admin/content-checks'));
    const field = page.getByRole('textbox', { name: /^Body\*?$/ });
    await field.fill(body);
    await field.blur();
    await checked;
    await settled(page);
}
