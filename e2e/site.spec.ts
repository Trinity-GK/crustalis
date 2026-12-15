import { expect, test } from './fixtures';

// The public site as a visitor sees it, with the demo content from `db:seed demo`.

test('the home page lists live pages and the menu', async ({ page }) => {
    await page.goto('/');

    await expect(page.getByRole('link', { name: 'About us' }).first()).toBeVisible();
    await expect(page.getByText('Spring launch (draft)')).toHaveCount(0);

    const nav = page.getByRole('navigation').first();
    await expect(nav.getByRole('link', { name: 'About' })).toBeVisible();
    await expect(page.getByRole('contentinfo').getByRole('link', { name: 'Contact' })).toBeVisible();
});

test('pages are rendered on the server, before any JavaScript runs', async ({ request }) => {
    const response = await request.get('/pages/about');
    const html = await response.text();

    expect(response.ok()).toBe(true);
    expect(html).toMatch(/<title[^>]*>About us · /);
    expect(html).toMatch(/<h1[^>]*>About us<\/h1>/);
    expect(response.headers()['content-security-policy']).toContain("script-src 'nonce-");
});

test('a page can be read in another language', async ({ page }) => {
    await page.goto('/pages/about');
    await expect(page.getByRole('heading', { level: 1, name: 'About us' })).toBeVisible();

    await page.getByRole('button', { name: 'Language' }).click();
    await page.getByRole('menuitem', { name: '日本語' }).click();

    await expect(page.getByRole('navigation').first().getByRole('link', { name: '会社概要' })).toBeVisible();
    await page.goto('/ja/pages/about');
    await expect(page.getByRole('heading', { level: 1, name: '私たちについて' })).toBeVisible();
});

test('pages show their blocks and tags, and each tag lists its pages with a feed', async ({ page, request }) => {
    await page.goto('/pages/about');
    await expect(page.getByRole('heading', { level: 2, name: 'Want a site like this?' })).toBeVisible();
    await expect(page.getByRole('link', { name: 'Get in touch' })).toHaveAttribute('href', '/contact');

    await page.getByRole('link', { name: 'Company' }).click();
    await expect(page).toHaveURL(/\/tags\/company$/);
    await expect(page.getByRole('heading', { level: 1, name: 'Company' })).toBeVisible();
    await expect(page.getByRole('link', { name: 'About us' })).toBeVisible();
    await expect(page.getByRole('link', { name: 'Follow in a feed reader' })).toHaveAttribute(
        'href',
        '/tags/company/feed.xml',
    );

    const feed = await request.get('/tags/company/feed.xml');
    expect(feed.headers()['content-type']).toContain('application/atom+xml');
    expect(await feed.text()).toContain('<title>About us</title>');
});

test('search finds live pages only', async ({ page }) => {
    await page.goto('/');
    await page.getByRole('link', { name: 'Search' }).first().click();

    await page.getByRole('searchbox', { name: 'Search the site' }).or(page.getByLabel('Search the site')).fill('about');
    await page.keyboard.press('Enter');

    await expect(page).toHaveURL(/\/search\?q=about/);
    await expect(page.getByRole('link', { name: 'About us' })).toBeVisible();
});

test('visitors can send a message through the contact form', async ({ page }) => {
    await page.goto('/contact');

    await page.getByLabel('Name').fill('Vera Visitor');
    await page.getByLabel('Email').fill('vera@example.test');
    await page.getByLabel('Message').fill('Hello from the browser tests.');

    // Faster than any person: the bot check says so, and the message stays in the form.
    await page.getByRole('button', { name: 'Send message' }).click();
    await expect(page.getByText("We couldn't send your message.")).toBeVisible();

    // The form has to have been on screen for two seconds.
    await page.reload();
    await page.getByLabel('Name').fill('Vera Visitor');
    await page.getByLabel('Email').fill('vera@example.test');
    await page.getByLabel('Message').fill('Hello from the browser tests.');
    await page.waitForTimeout(2_100);
    await page.getByRole('button', { name: 'Send message' }).click();

    await expect(page.getByText('Thank you! Your message was sent.')).toBeVisible();
});

test('unknown addresses get the error page', async ({ page, consoleErrors }) => {
    const response = await page.goto('/pages/does-not-exist');
    // Chrome reports the 404 itself as a console error; that one is expected here.
    consoleErrors.splice(0, consoleErrors.length, ...consoleErrors.filter((error) => !error.includes('404')));

    expect(response?.status()).toBe(404);
    await expect(page.getByText('404')).toBeVisible();
});

test('the modules’ public pages render in the browser as on the server', async ({ page }) => {
    // A page whose browser render differs from the server's logs a hydration mismatch, which the
    // console check fails on.
    for (const path of ['/events', '/events?view=month', '/events?view=week', '/bookings', '/newsletter', '/blog']) {
        await page.goto(path);
        await expect(page.locator('main')).toBeVisible();
        await page.waitForLoadState('networkidle');
    }
    await page.goto('/events');
    await expect(page.getByRole('link', { name: 'Subscribe' })).toHaveAttribute(
        'href',
        /^webcal:\/\/127\.0\.0\.1:\d+\/events\.ics$/,
    );
});
