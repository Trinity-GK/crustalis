// Starts the CMS for the browser tests (`npm run test:e2e`): a fresh demo database, the SSR server,
// and the admin and site services on spare ports, run the way production runs them (built assets,
// strict CSP, server rendering). Playwright starts this and stops it when the tests are done.
//
// The binary comes from E2E_BINARY, or is built into target/e2e (its own directory, so a dev server
// holding target/debug doesn't block the build).

import { spawn, spawnSync } from 'node:child_process';
import { existsSync, rmSync } from 'node:fs';

// E2E_PORT moves all three, so two checkouts (or two projects made from this one) can run their
// browser tests at once; `npm run ci` picks a free one.
const PORT = Number(process.env.E2E_PORT ?? 8040);
export const SITE_URL = `http://127.0.0.1:${PORT}`;
export const ADMIN_URL = `http://localhost:${PORT + 1}`;
// Not the usual 13714, which a developer's SSR server (maybe another project's) may hold.
const SSR_PORT = String(PORT + 5700);
const SSR_URL = `http://127.0.0.1:${SSR_PORT}`;
const DATABASE = 'storage/app/e2e.sqlite';
const children = [];

if (existsSync('public/hot')) {
    fail("Vite's dev server is running (public/hot). Stop it and run `npm run build:ssr` first.");
}
if (!existsSync('public/build/manifest.json') || !existsSync('bootstrap/ssr/ssr.js')) {
    fail('No production build. Run `npm run build:ssr` first.');
}

const exe = process.platform === 'win32' ? '.exe' : '';
let binary = process.env.E2E_BINARY;
if (!binary) {
    run('cargo', ['build', '--quiet', '--target-dir', 'target/e2e']);
    binary = `target/e2e/debug/laravel-rust-cms${exe}`;
}

// Everything the two services share goes through the one database (cache and sessions too), the
// way Redis joins separate services in production.
const env = {
    ...process.env,
    APP_ENV: 'local',
    APP_DEBUG: 'false',
    APP_LOCALES: 'en,ja',
    DB_CONNECTION: 'sqlite',
    DATABASE_URL: `sqlite://${DATABASE}?mode=rwc&journal_mode=wal&busy_timeout=30000`,
    CACHE_STORE: 'database',
    SESSION_DRIVER: 'database',
    QUEUE_CONNECTION: 'sync',
    BROADCAST_CONNECTION: 'log',
    MAIL_MAILER: 'log',
    SEARCH_ENGINE: 'database',
    REQUIRE_STAFF_2FA: 'false',
    REGISTRATION_ENABLED: 'true',
    // On, so the browser tests cover a module's settings and permissions.
    EXAMPLES_ENABLED: 'true',
    HEALTH_TOKEN: '',
    TRUSTED_PROXIES: '',
    SITE_URL,
    ADMIN_URL,
    SSR_URL,
};

for (const file of [DATABASE, `${DATABASE}-wal`, `${DATABASE}-shm`]) rmSync(file, { force: true });
run(binary, ['migrate', '--force'], env);
run(binary, ['db:seed', 'demo'], env);

start('ssr', 'node', ['--import', './scripts/lib/ssr-port.mjs', 'bootstrap/ssr/ssr.js'], { ...env, SSR_PORT });
await ready(`${SSR_URL}/health`);
start('admin', binary, [], {
    ...env,
    APP_ROLE: 'admin',
    APP_URL: ADMIN_URL,
    SERVER_PORT: String(PORT + 1),
    SESSION_COOKIE: 'e2e_admin',
});
await ready(`${ADMIN_URL}/up`);
start('site', binary, [], {
    ...env,
    APP_ROLE: 'site',
    APP_URL: SITE_URL,
    SERVER_PORT: String(PORT),
    SESSION_COOKIE: 'e2e_site',
    INERTIA_SSR: 'true',
});

for (const signal of ['SIGINT', 'SIGTERM']) process.on(signal, stop);
process.on('exit', stop);

function start(name, command, args, environment) {
    const child = spawn(command, args, { env: environment, stdio: ['ignore', 'inherit', 'inherit'] });
    child.on('exit', (code) => {
        if (code !== null) fail(`${name} exited with code ${code}`);
    });
    children.push(child);
}

function stop() {
    for (const child of children) child.kill();
}

async function ready(url) {
    for (let attempt = 0; attempt < 120; attempt++) {
        try {
            if ((await fetch(url)).ok) return;
        } catch {
            // Not listening yet.
        }
        await new Promise((resolve) => setTimeout(resolve, 500));
    }
    fail(`${url} never answered`);
}

function run(command, args, environment = process.env) {
    const result = spawnSync(command, args, { env: environment, stdio: 'inherit' });
    if (result.status !== 0) fail(`${command} ${args.join(' ')} failed`);
}

function fail(message) {
    console.error(`e2e: ${message}`);
    stop();
    process.exit(1);
}
