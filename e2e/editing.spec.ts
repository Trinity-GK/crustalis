import { ADMIN_URL, AUTH, expect, test } from './fixtures';

test.use({ storageState: AUTH.admin });

test('a save over a newer version is refused and keeps the text', async ({ browser, page }) => {
    await page.goto(`${ADMIN_URL}/admin/pages`);
    await page.getByRole('link', { name: 'New page' }).click();
    await page.getByRole('textbox', { name: /^Title\*?$/ }).fill('Edited twice');
    await page.getByRole('textbox', { name: /^Body\*?$/ }).fill('First version.');
    await page.getByRole('button', { name: 'Create page', exact: true }).click();
    await expect(page.getByText('Page created.', { exact: true })).toBeVisible();
    await page
        .getByRole('row', { name: /Edited twice/ })
        .getByRole('link', { name: 'Edit' })
        .click();
    await expect(page).toHaveURL(/\/admin\/pages\/\d+\/edit$/);
    const editUrl = page.url();

    // The same editor in a second tab saves first.
    const other = await (await browser.newContext({ storageState: AUTH.admin })).newPage();
    await other.goto(editUrl);
    await other.getByRole('textbox', { name: /^Body\*?$/ }).fill('Saved from the other tab.');
    await other.getByRole('button', { name: 'Save', exact: true }).click();
    await expect(other.getByText('Page saved.', { exact: true })).toBeVisible();

    await page.getByRole('textbox', { name: /^Body\*?$/ }).fill('My unsaved text.');
    await page.getByRole('button', { name: 'Save', exact: true }).click();

    await expect(page.locator('[data-test="save-conflict"]')).toContainText('Someone else saved this page');
    await expect(page.getByRole('textbox', { name: /^Body\*?$/ })).toHaveValue('My unsaved text.');
    await other.context().close();
});
