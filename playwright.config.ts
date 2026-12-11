import { defineConfig, devices } from '@playwright/test';

// Browser tests (`npm run test:e2e`) against the real app: built assets, server rendering and the
// production CSP, with a fresh demo database each run. See docs/testing.md.
const SITE_URL = `http://127.0.0.1:${Number(process.env.E2E_PORT ?? 8040)}`;

export default defineConfig({
    testDir: 'e2e',
    fullyParallel: false,
    // One database for every test: they run one at a time, in file order.
    workers: 1,
    forbidOnly: Boolean(process.env.CI),
    retries: process.env.CI ? 1 : 0,
    reporter: process.env.CI ? [['github'], ['html', { open: 'never' }]] : 'list',
    use: {
        baseURL: SITE_URL,
        trace: 'retain-on-failure',
        locale: 'en-US',
    },
    projects: [
        { name: 'setup', testMatch: /auth\.setup\.ts/ },
        { name: 'chromium', use: { ...devices['Desktop Chrome'], locale: 'en-US' }, dependencies: ['setup'] },
    ],
    webServer: {
        command: 'node scripts/e2e-server.mjs',
        url: `${SITE_URL}/up`,
        timeout: 600_000,
        reuseExistingServer: false,
        stdout: 'pipe',
        stderr: 'pipe',
    },
});
