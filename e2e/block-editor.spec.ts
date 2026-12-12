import { ADMIN_URL, AUTH, expect, test } from './fixtures';

// The visual body editor: text and a block written through its form end up as the same Markdown, and
// a body it can't keep (a table) stays in the Markdown editor, unchanged.

test.use({ storageState: AUTH.admin });

test.beforeEach(async ({ page }) => {
    await page.addInitScript(() => localStorage.setItem('cms.body-editor', 'visual'));
});

const markdown = (page: import('@playwright/test').Page) => page.getByRole('textbox', { name: /^Body\*?$/ });

test('a hero block is added through its form and written as a fence', async ({ page }) => {
    await page.goto(`${ADMIN_URL}/admin/pages/create`);

    const editor = page.locator('.ProseMirror');
    await editor.click();
    await page.keyboard.type('We bake every morning.');

    await page.getByRole('button', { name: 'Insert block' }).click();
    await page.getByRole('menuitem', { name: 'Hero' }).click();

    const form = page.getByRole('dialog', { name: 'Hero' });
    await form.getByRole('textbox', { name: 'Title' }).fill('Fresh bread daily');
    await form.getByRole('textbox', { name: 'Label' }).fill('Visit us');
    await form.getByRole('textbox', { name: 'Address' }).fill('/contact');
    await form.getByRole('button', { name: 'Done' }).click();

    await expect(page.getByTestId('block').getByRole('heading', { name: 'Fresh bread daily' })).toBeVisible();

    await page.getByRole('button', { name: 'Markdown', exact: true }).click();
    await expect(markdown(page)).toHaveValue(
        /^We bake every morning\.\n\n```hero\ntitle: Fresh bread daily\nbutton: Visit us \| \/contact\n```\s*$/,
    );
});

test('a body with a table stays in Markdown, unchanged', async ({ page }) => {
    await page.goto(`${ADMIN_URL}/admin/pages/create`);
    const table = 'Prices:\n\n| Bread | Price |\n| --- | --- |\n| Rye | 4 |\n';

    await page.getByRole('button', { name: 'Markdown', exact: true }).click();
    await markdown(page).fill(table);
    await page.getByRole('button', { name: 'Visual', exact: true }).click();

    await expect(page.getByText('This body stays in Markdown')).toBeVisible();
    await expect(markdown(page)).toHaveValue(table);
});
