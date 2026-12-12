// Starts the CMS for the browser tests (`npm run test:e2e`): a fresh demo database, the SSR server,
// and the admin and site services on spare ports, run the way production runs them (built assets,
// strict CSP, server rendering). Playwright starts this and stops it when the tests are done.
//
// Beside a running Vite dev server, the servers run from target/e2e-base, which leaves out
// public/hot.
//
// The binary comes from E2E_BINARY, or is built into target/e2e (its own directory, so a dev server
// holding target/debug doesn't block the build).

import { spawn, spawnSync } from 'node:child_process';
import {
    copyFileSync,
    existsSync,
    lstatSync,
    mkdirSync,
    readdirSync,
    rmdirSync,
    rmSync,
    statSync,
    symlinkSync,
    unlinkSync,
} from 'node:fs';
import { join, resolve } from 'node:path';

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

if (!existsSync('public/build/manifest.json') || !existsSync('bootstrap/ssr/ssr.js')) {
    fail('No production build. Run `npm run build:ssr` first.');
}

// Beside a running Vite dev server the app would load its pages from it (public/hot says where), so
// the servers get a folder of their own: links to this checkout's folders, and public/ without hot.
const BASE = 'target/e2e-base';
const basePath = existsSync('public/hot') ? separateBase() : undefined;

const exe = process.platform === 'win32' ? '.exe' : '';
let binary = process.env.E2E_BINARY;
if (!binary) {
    run('cargo', ['build', '--quiet', '--target-dir', 'target/e2e']);
    binary = `target/e2e/debug/crustalis${exe}`;
}

// Everything the two services share goes through the one database (cache and sessions too), the
// way Redis joins separate services in production.
const env = {
    ...process.env,
    APP_ENV: 'local',
    ...(basePath && { APP_BASE_PATH: basePath }),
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

function separateBase() {
    removeBase();
    mkdirSync(join(BASE, 'public'), { recursive: true });
    for (const folder of ['bootstrap', 'database', 'modules', 'resources', 'storage']) {
        if (existsSync(folder)) symlinkSync(resolve(folder), join(BASE, folder), 'junction');
    }
    for (const entry of readdirSync('public')) {
        if (entry === 'hot') continue;
        const from = resolve('public', entry);
        if (statSync(from).isDirectory()) symlinkSync(from, join(BASE, 'public', entry), 'junction');
        else copyFileSync(from, join(BASE, 'public', entry));
    }

    return BASE;
}

/** Removes the links first, so nothing behind them is deleted. */
function removeBase() {
    for (const folder of [BASE, join(BASE, 'public')]) {
        if (!existsSync(folder)) continue;
        for (const entry of readdirSync(folder)) {
            const path = join(folder, entry);
            if (!lstatSync(path).isSymbolicLink()) continue;
            try {
                unlinkSync(path);
            } catch {
                rmdirSync(path);
            }
        }
    }
    rmSync(BASE, { recursive: true, force: true });
}
