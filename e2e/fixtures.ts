import { test as base, expect } from '@playwright/test';

export { expect };
export const SITE_URL = 'http://127.0.0.1:8040';
export const ADMIN_URL = 'http://localhost:8041';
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
            const errors: string[] = [];
            page.on('console', (message) => {
                if (message.type() === 'error') errors.push(message.text());
            });
            page.on('pageerror', (error) => errors.push(error.message));

            await use(errors);

            expect(errors, 'browser console errors').toEqual([]);
        },
        { auto: true },
    ],
});
