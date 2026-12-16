import { type Page, test as base, expect } from '@playwright/test';

export { expect };
// The site on E2E_PORT (8040 unless set), the admin on the next port: see scripts/e2e-server.mjs.
const PORT = Number(process.env.E2E_PORT ?? 8040);
export const SITE_URL = `http://127.0.0.1:${PORT}`;
export const ADMIN_URL = `http://localhost:${PORT + 1}`;
export const PASSWORD = 'Demo-Password-2026';

/** Signed-in browser states saved by `auth.setup.ts`. */
export const AUTH = {
    admin: 'e2e/.auth/admin.json',
    customer: 'e2e/.auth/customer.json',
};

/**
 * Every test fails on a browser console error or an uncaught exception: CSP violations, hydration
 * mismatches and broken scripts all show up there first.
 */
export const test = base.extend<{ consoleErrors: string[] }>({
    consoleErrors: [
        async ({ page }, use) => {
            // Tests type page bodies as Markdown unless they open the visual editor themselves.
            await page.addInitScript(() => {
                if (!localStorage.getItem('cms.body-editor')) localStorage.setItem('cms.body-editor', 'markdown');
            });
            const errors: string[] = [];
            page.on('console', (message) => {
                // A 422 is a form's answer (live validation or a refused save), shown on the page.
                if (message.type() === 'error' && !message.text().includes('status of 422'))
                    errors.push(message.text());
            });
            page.on('pageerror', (error) => errors.push(error.message));

            await use(errors);

            expect(errors, 'browser console errors').toEqual([]);
        },
        { auto: true },
    ],
});

/**
 * Waits until the page's own background requests (such as the admin's notifications count) have
 * finished. The server saves the whole session at the end of every request, so one still running
 * when the test moves on can finish last and write back the session from before: a flashed toast,
 * a validation error or where `/confirm-password` should return to is lost.
 */
export async function settled(page: Page): Promise<void> {
    await page.waitForLoadState('networkidle');
}

/** Waits until Vue has taken over the server-rendered page, so its buttons respond to clicks. */
export async function hydrated(page: Page): Promise<void> {
    await page.waitForFunction(() => [...document.body.children].some((element) => '__vue_app__' in element));
}
