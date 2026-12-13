import { deflateSync } from 'node:zlib';
import type { Page } from '@playwright/test';
import { ADMIN_URL, AUTH, PASSWORD, expect, test } from './fixtures';

// Admin screens added with modules, content types and image framing, and what they change on the site.

test.use({ storageState: AUTH.admin });

test('settings link to each module that has settings', async ({ page }) => {
    await page.goto(`${ADMIN_URL}/admin/settings`);

    const modules = page.locator('section', { has: page.getByRole('heading', { name: 'Module settings' }) });
    await modules.getByRole('link', { name: 'Examples', exact: true }).click();

    await expect(page).toHaveURL(`${ADMIN_URL}/admin/settings/modules/examples`);
    await expect(page.getByLabel('Introduction', { exact: true })).toBeVisible();
});

test("a module's settings change its public page", async ({ page }) => {
    await page.goto(`${ADMIN_URL}/admin/settings/modules/examples`);

    await page.getByLabel('Introduction', { exact: true }).fill('Hello from the browser tests');
    await page.getByLabel('Recent pages to list', { exact: true }).fill('1');
    await page.getByRole('button', { name: 'Save settings' }).click();
    await expect(page.getByText('Settings saved.', { exact: true })).toBeVisible();

    await page.goto('/examples');
    await expect(page.getByText('Hello from the browser tests', { exact: true })).toBeVisible();
    const prefetching = page
        .locator('div')
        .filter({ has: page.getByText('Prefetching links', { exact: true }) })
        .filter({ has: page.getByRole('list') })
        .last();
    await expect(prefetching.getByRole('listitem')).toHaveCount(1);
});

test("a role can be granted a module's permission, grouped under the module", async ({ page }) => {
    // Changing roles asks for the password again.
    await page.goto(`${ADMIN_URL}/confirm-password`);
    await page.getByLabel('Password').fill(PASSWORD);
    await page.getByRole('button', { name: 'Confirm' }).click();
    await expect(page).not.toHaveURL(/confirm-password/);

    await page.goto(`${ADMIN_URL}/admin/roles/create`);
    await expect(page.getByRole('separator').filter({ hasText: 'Examples' })).toBeVisible();

    await page.getByRole('textbox', { name: /^Name\*?$/ }).fill('Announcer');
    await page.getByRole('textbox', { name: /^Key\*?$/ }).fill('announcer');
    await announce(page).check();
    await page.getByRole('button', { name: 'Create role' }).click();
    await expect(page.getByText('Role created.', { exact: true })).toBeVisible();

    await page.goto(`${ADMIN_URL}/admin/roles`);
    await page
        .getByRole('row', { name: /Announcer/ })
        .getByRole('link')
        .first()
        .click();
    await expect(announce(page)).toBeChecked();
});

/** The examples module's permission: every checkbox is named after the "Permissions" field, so find it by its text. */
function announce(page: Page) {
    return page
        .locator('div')
        .filter({ has: page.getByText('examples.announce', { exact: true }) })
        .filter({ has: page.getByRole('checkbox') })
        .last()
        .getByRole('checkbox');
}

test('a post with its fields shows in the blog', async ({ page }) => {
    await page.goto(`${ADMIN_URL}/admin/content/post`);
    await page.getByRole('link', { name: 'New Post', exact: true }).click();

    await page.getByRole('textbox', { name: /^Title\*?$/ }).fill('Notes from the field');
    await page.getByRole('textbox', { name: 'Byline', exact: true }).fill('By the browser tests');
    await page.getByRole('textbox', { name: /^Body\*?$/ }).fill('A post written by a **browser**.');
    await page.getByRole('combobox', { name: 'Status' }).click();
    await page.getByRole('option', { name: 'Published' }).click();
    await page.getByRole('button', { name: 'Save', exact: true }).click();
    await expect(page.getByText('Saved.', { exact: true })).toBeVisible();

    await page.goto('/blog');
    await page
        .getByRole('link', { name: /Notes from the field/ })
        .first()
        .click();
    await expect(page.getByRole('heading', { level: 1, name: 'Notes from the field' })).toBeVisible();
    await expect(page.getByText('By the browser tests', { exact: true })).toBeVisible();
});

test("a focal point changes the image's resized copies", async ({ page }) => {
    await page.goto(`${ADMIN_URL}/admin/media`);
    await page.locator('input[type="file"]').setInputFiles({
        name: 'framing.png',
        mimeType: 'image/png',
        buffer: png(320, 160),
    });
    await page.getByRole('button', { name: 'Upload', exact: true }).click();
    await expect(page.getByText('Image uploaded.', { exact: true })).toBeVisible();

    const card = page
        .locator('div')
        .filter({ has: page.getByText('framing.png', { exact: true }) })
        .filter({ has: page.locator('img') })
        .last();
    const picture = card.locator('img').first();
    await expect(picture).toHaveAttribute('srcset', /\/w\d+\.\w+/);

    await card.getByRole('button', { name: 'Framing', exact: true }).click();
    const dialog = page.getByRole('dialog', { name: 'Focal point and crop' });
    const frame = dialog.getByTestId('framing-image');
    // The dialog animates open: measure the image once it has stopped moving.
    let box = await frame.boundingBox();
    await expect(async () => {
        const settled = await frame.boundingBox();
        const same = JSON.stringify(settled) === JSON.stringify(box);
        box = settled;
        expect(same && settled !== null).toBe(true);
    }).toPass({ intervals: [100] });
    if (!box) throw new Error('the framing image has no size');
    await page.mouse.click(box.x + box.width * 0.25, box.y + box.height * 0.75);
    await expect(dialog.getByText(/Focal point: 2\d(\.\d+)?% across, 7\d(\.\d+)?% down/)).toBeVisible();
    await dialog.getByRole('button', { name: 'Save', exact: true }).click();
    await expect(page.getByText('Framing saved.', { exact: true })).toBeVisible();

    // The framing's fingerprint is part of each copy's name, so caches serve the new crop.
    await expect(picture).toHaveAttribute('srcset', /\/w\d+-[0-9a-f]{8}\.\w+/);
});

/** A plain grey PNG of the given size. */
function png(width: number, height: number): Buffer {
    const crcTable = Array.from({ length: 256 }, (_, n) => {
        let c = n;
        for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
        return c >>> 0;
    });
    const crc = (bytes: Buffer) => {
        let c = 0xffffffff;
        for (const byte of bytes) c = crcTable[(c ^ byte) & 0xff] ^ (c >>> 8);
        return (c ^ 0xffffffff) >>> 0;
    };
    const chunk = (type: string, data: Buffer) => {
        const body = Buffer.concat([Buffer.from(type), data]);
        const length = Buffer.alloc(4);
        length.writeUInt32BE(data.length);
        const sum = Buffer.alloc(4);
        sum.writeUInt32BE(crc(body));
        return Buffer.concat([length, body, sum]);
    };

    const header = Buffer.alloc(13);
    header.writeUInt32BE(width, 0);
    header.writeUInt32BE(height, 4);
    header.set([8, 2, 0, 0, 0], 8);
    const row = Buffer.concat([Buffer.from([0]), Buffer.alloc(width * 3, 0x88)]);
    const pixels = Buffer.concat(Array.from({ length: height }, () => row));

    return Buffer.concat([
        Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
        chunk('IHDR', header),
        chunk('IDAT', deflateSync(pixels)),
        chunk('IEND', Buffer.alloc(0)),
    ]);
}

test('modules with several screens get one sidebar entry with a submenu', async ({ page }) => {
    await page.goto(`${ADMIN_URL}/admin/not-found`);
    const sidebar = page.getByRole('navigation').first();

    // Open on the page shown: the redirects module's two screens sit under one entry.
    await expect(sidebar.getByRole('link', { name: '404 log', exact: true })).toBeVisible();
    await sidebar.getByRole('link', { name: 'Redirects', exact: true }).click();
    await expect(page).toHaveURL(`${ADMIN_URL}/admin/redirects`);

    // Modules can also file an entry under the core's groups, such as System.
    await sidebar.getByRole('button', { name: 'System' }).click();
    await sidebar.getByRole('link', { name: 'Audit log', exact: true }).click();
    await expect(page).toHaveURL(`${ADMIN_URL}/admin/audit`);

    // Or under another entry: forms sit with the messages they send, broken links with pages.
    await sidebar.getByRole('button', { name: 'Messages' }).click();
    await sidebar.getByRole('link', { name: 'Forms', exact: true }).click();
    await expect(page).toHaveURL(`${ADMIN_URL}/admin/forms`);
    await sidebar.getByRole('button', { name: 'Pages' }).click();
    await sidebar.getByRole('link', { name: 'Pages', exact: true }).click();
    await expect(page).toHaveURL(`${ADMIN_URL}/admin/pages`);
    await expect(sidebar.getByRole('link', { name: 'Broken links', exact: true })).toBeVisible();
});
