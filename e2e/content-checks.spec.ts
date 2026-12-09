import { ADMIN_URL, AUTH, expect, test } from './fixtures';

// The editor's Checks panel: problems appear as the body is typed, and publishing with errors asks first.

test.use({ storageState: AUTH.admin });

test('the checks panel follows the body and publishing with errors asks first', async ({ page }) => {
    await page.goto(`${ADMIN_URL}/admin/pages/create`);
    const checks = page.getByTestId('content-checks');

    await page.getByRole('textbox', { name: /^Title\*?$/ }).fill('Checked page');
    await page.getByRole('textbox', { name: /^Excerpt/ }).fill('A page the checks look at.');
    await page
        .getByRole('textbox', { name: /^Body\*?$/ })
        .fill('![](/missing.png)\n\nSee [click here](https://example.com/pricing).');

    await expect(
        checks.getByRole('listitem').filter({ hasText: 'An image has no alt text: /missing.png' }),
    ).toBeVisible();
    await expect(
        checks.getByRole('listitem').filter({ hasText: "A link's text doesn't say where it goes: “click here”" }),
    ).toBeVisible();
    await expect(checks.getByText('Errors: 1', { exact: true })).toBeVisible();

    await page
        .getByRole('textbox', { name: /^Body\*?$/ })
        .fill('![A cat asleep](/missing.png)\n\nRead the [pricing guide](https://example.com).');
    await expect(checks.getByText('No problems found.', { exact: true })).toBeVisible();

    await page.getByRole('textbox', { name: /^Body\*?$/ }).fill('![](/missing.png)');
    await expect(checks.getByText('Errors: 1', { exact: true })).toBeVisible();

    await page.getByRole('combobox', { name: 'Status' }).click();
    await page.getByRole('option', { name: 'Published', exact: true }).click();
    await page.getByRole('button', { name: 'Create page' }).click();

    const dialog = page.getByRole('dialog', { name: 'Publish with errors?' });
    await expect(dialog).toBeVisible();
    await dialog.getByRole('button', { name: 'Publish anyway' }).click();

    await expect(page.getByText('Page created.', { exact: true })).toBeVisible();
});
