import type { Browser, Page } from '@playwright/test';
import { ADMIN_URL, AUTH, PASSWORD, SITE_URL, expect, hydrated, test } from './fixtures';

// The member modules (submissions, reports, profiles) end to end: a member and staff take turns,
// each in their own browser. Every link that crosses from the admin to the site must be on the
// site's address, never the admin's.

test.describe.configure({ mode: 'serial' });
test.use({ storageState: AUTH.customer });

const suffix = Date.now().toString(36);
const title = `Tomatoes on a windowsill ${suffix}`;
const handle = `casey-${suffix}`.slice(0, 30);
let entryUrl = '';

/** A browser nobody signed in to: `test.use`'s storage state would otherwise carry over. */
function signedOut(browser: Browser) {
    return browser.newContext({ storageState: { cookies: [], origins: [] }, locale: 'en-US', baseURL: SITE_URL });
}

async function as(browser: Browser, state: string): Promise<Page> {
    const context = await browser.newContext({ storageState: state, locale: 'en-US', baseURL: SITE_URL });
    return context.newPage();
}

test('members post entries of a type staff open, and staff approve them', async ({ page, browser }) => {
    const admin = await as(browser, AUTH.admin);
    await admin.goto(`${ADMIN_URL}/admin/submissions/types`);
    const posts = admin.locator('form').filter({ has: admin.getByRole('heading', { name: /^(blog )?posts$/i }) });
    const open = posts.getByRole('switch', { name: 'Members can post these' });
    if ((await open.getAttribute('aria-checked')) !== 'true') await open.click();
    await expect(posts.getByRole('switch', { name: 'Staff approve each one before it goes live' })).toHaveAttribute(
        'aria-checked',
        'true',
    );
    await posts.getByRole('button', { name: 'Save' }).click();
    await expect(admin.getByText('Saved.').first()).toBeVisible();

    await page.goto('/submissions');
    await page.getByRole('link', { name: /^New post$/i }).click();
    await page.getByLabel('Title').fill(title);
    await page.getByLabel('Summary').fill('Three pots, one window and a summer of salads.');
    await page.getByLabel('Text').fill('Start with **cherry** tomatoes: they forgive a short summer.');
    await page.getByRole('button', { name: 'Send for review' }).click();
    await expect(page.getByText('Waiting for review').first()).toBeVisible();

    await admin.goto(`${ADMIN_URL}/admin/submissions`);
    await admin.getByRole('link', { name: title }).click();
    await expect(admin.getByText('cherry').first()).toBeVisible();
    await admin.getByRole('button', { name: 'Approve and publish' }).click();
    await expect(admin.getByText('Approved: the entry is live.').first()).toBeVisible();
    // Staff's link to the entry is on the public site, not on the admin's address.
    const seeIt = admin.getByRole('link', { name: 'See it on the site' });
    await expect(seeIt).toHaveAttribute('href', new RegExp(`^${SITE_URL.replace(/\./g, '\\.')}/`));

    await page.goto('/submissions');
    const row = page.locator('li').filter({ hasText: title });
    await expect(row.getByText('Live')).toBeVisible();
    await row.getByRole('link', { name: 'View on the site' }).click();
    await expect(page.getByRole('heading', { level: 1, name: title })).toBeVisible();
    entryUrl = page.url();
    expect(entryUrl.startsWith(SITE_URL)).toBe(true);

    await admin.context().close();
});

test('members report what they see, and staff take it down', async ({ browser }) => {
    expect(entryUrl, 'the entry the first test put live').not.toBe('');
    // Staff are members of the site too: the admin signs in there to report the customer's entry.
    const reporter = await (await signedOut(browser)).newPage();
    await reporter.goto('/login');
    await reporter.getByLabel('Email').fill('demo-admin@example.test');
    await reporter.getByLabel('Password').fill(PASSWORD);
    await reporter.getByRole('button', { name: 'Log in' }).click();
    await expect(reporter).not.toHaveURL(/\/login/);

    await reporter.goto(entryUrl);
    await hydrated(reporter);
    await reporter.getByRole('button', { name: 'Report' }).click();
    await reporter.getByLabel('What is wrong with it?').selectOption('spam');
    await reporter.getByLabel('Anything staff should know (optional)').fill('Looks like an advert.');
    await reporter.getByRole('button', { name: 'Send report' }).click();
    await expect(reporter.getByText('Reported. Thanks.')).toBeVisible();
    await reporter.context().close();

    const admin = await as(browser, AUTH.admin);
    await admin.goto(`${ADMIN_URL}/admin/reports`);
    const card = admin
        .locator('div')
        .filter({ hasText: title })
        .filter({ has: admin.getByRole('button', { name: 'Take the entry down' }) })
        .last();
    await expect(card.getByText('Looks like an advert.')).toBeVisible();
    await expect(card.getByRole('link', { name: 'See it on the site' })).toHaveAttribute(
        'href',
        new RegExp(`^${SITE_URL.replace(/\./g, '\\.')}/`),
    );
    await card.getByRole('button', { name: 'Take the entry down' }).click();
    await expect(admin.getByText('Nothing waiting. Reports members send show up here.')).toBeVisible();
    await admin.context().close();

    const visitor = await (await signedOut(browser)).newPage();
    const gone = await visitor.goto(entryUrl);
    expect(gone?.status()).toBe(404);
    await visitor.context().close();
});

test('the member sees why their entry was taken down', async ({ page }) => {
    await page.goto('/submissions');
    const row = page.locator('li').filter({ hasText: title });
    await expect(row.getByText('Sent back')).toBeVisible();
    await expect(row.getByText('Taken down after a report.')).toBeVisible();
});

test('members show a public profile, and staff can hide it', async ({ page, browser }) => {
    await page.goto('/settings/public-profile');
    await page.getByLabel('Handle').fill(handle);
    await page.getByLabel('Display name').fill('Casey C.');
    await page.getByLabel('About you').fill('Grows tomatoes on every windowsill.');
    await page.getByRole('checkbox', { name: 'Show my profile to everyone' }).click();
    await page.getByRole('button', { name: 'Save profile' }).click();
    await expect(page.getByText('Your profile is at')).toBeVisible();

    const visitor = await (await signedOut(browser)).newPage();
    await visitor.goto(`/people/${handle}`);
    await expect(visitor.getByRole('heading', { level: 1, name: 'Casey C.' })).toBeVisible();
    await expect(visitor.getByText('Grows tomatoes on every windowsill.')).toBeVisible();
    // Profiles stay out of search engines unless their member says otherwise.
    await expect(visitor.locator('meta[name="robots"]')).toHaveAttribute('content', /noindex/);

    const admin = await as(browser, AUTH.admin);
    await admin.goto(`${ADMIN_URL}/admin/profiles`);
    const row = admin
        .locator('div')
        .filter({ hasText: handle })
        .filter({ has: admin.getByRole('button', { name: 'Hide' }) })
        .last();
    await expect(row.getByRole('link', { name: 'See it on the site' })).toHaveAttribute(
        'href',
        `${SITE_URL}/people/${handle}`,
    );
    await row.getByRole('button', { name: 'Hide' }).click();
    await expect(admin.getByText('Hidden by staff').first()).toBeVisible();
    await admin.context().close();

    const hidden = await visitor.goto(`/people/${handle}`);
    expect(hidden?.status()).toBe(404);
    await visitor.context().close();

    await page.reload();
    await expect(page.getByText('Staff hid your profile')).toBeVisible();
});
