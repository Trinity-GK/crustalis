// CI on this machine (`npm run ci`): the jobs of .github/workflows/ci.yml. Independent jobs run at
// the same time, each into its own log under target/ci/, and the first failure stops the rest.
// GitHub Actions only runs when started by hand.
//
//   npm run ci                      what the changes since main need (scripts/lib/ci-plan.mjs)
//   npm run ci -- --plan            show that plan without running it (and, on GitHub Actions, hand
//                                   it to the later jobs of .github/workflows/pr.yml)
//   npm run ci -- --base <ref>      compare with <ref> instead of origin/main
//   npm run ci -- --all             rust, frontend, audit and e2e, whatever changed
//   npm run ci -- rust frontend     only the jobs named, in full
//   npm run ci -- --full            also scaffold, the presets, the other UI kits and the modules in
//                                   modules.registry.json, in throwaway worktrees of HEAD, and the
//                                   backup and restore drill
//   npm run ci -- quick             the checks the pre-push hook runs (.githooks/pre-push)
//   npm run ci -- --failed          only the jobs that failed last time, with the same tests
//   npm run ci -- --fail-fast       stop the other jobs at the first failure (by default they finish,
//                                   so one run reports every failure and --failed reruns just those)
//
// Jobs: rust, frontend, audit, e2e, scaffold, presets, ui-kits, registry, restore-drill, quick.

import { spawn, spawnSync } from 'node:child_process';
import { createHash, randomBytes } from 'node:crypto';
import {
    appendFileSync,
    closeSync,
    existsSync,
    mkdirSync,
    openSync,
    readFileSync,
    rmSync,
    writeFileSync,
} from 'node:fs';
import { availableParallelism, tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { planFor } from './lib/ci-plan.mjs';
import { cmsVersion, compatible } from './lib/modules.mjs';
import { bootLockFailures } from './lib/test-retry.mjs';
import { hasDocker, testPostgres } from './lib/test-postgres.mjs';
import { fetchModule, registry as registered } from './lib/sources.mjs';
import { KITS, currentKit } from './lib/ui.mjs';

/** What the last `run(…, { tolerate: true })` printed (declared before the jobs run below use it). */
let lastOutput = '';

const DEFAULT = ['rust', 'frontend', 'audit', 'e2e'];
const FULL = [...DEFAULT, 'scaffold', 'presets', 'ui-kits', 'registry', 'restore-drill'];
const JOBS = [...FULL, 'quick'];
const PRESETS = ['minimal', 'blog', 'site', 'headless'];
const NO_ADMIN = ['minimal', 'headless'];
/** What the code generators write. */
const GENERATED = ['resources/js/shared', 'docs/modules', 'docs/modules.md', 'docker/railway'];

const ROOT = resolve('.');
const LOGS = join(ROOT, 'target', 'ci');
/** Which jobs failed in the last run (`--failed`). */
const LAST_RUN = join(LOGS, 'last-run.json');
/** Each throwaway checkout's own Cargo target folder, so they build side by side. */
const targets = new Map();

// Half the machine, so it stays usable while CI runs (CI_CORES to change it): at most four jobs at a
// time, sharing those cores between their builds and test runs.
const CORES = Number(process.env.CI_CORES) || Math.max(1, Math.floor(availableParallelism() / 2));
const AT_ONCE = Math.min(4, CORES);
process.env.CARGO_BUILD_JOBS ??= String(CORES);
process.env.RUST_TEST_THREADS ??= String(CORES);
// Thread counts alone don't hold it to that (the linker, Vite and Node start threads of their own),
// so CI and everything it starts are also pinned to that many processors.
if (!process.argv.includes('--unit')) pinTo(CORES);

function pinTo(cores) {
    if (cores >= availableParallelism()) return;
    if (process.platform === 'win32') {
        const mask = (1n << BigInt(Math.min(cores, 63))) - 1n;
        spawnSync('powershell', [
            '-NoProfile',
            '-Command',
            `(Get-Process -Id ${process.pid}).ProcessorAffinity = [IntPtr]${mask}`,
        ]);
    } else if (process.platform === 'linux') {
        spawnSync('taskset', ['-a', '-p', '-c', `0-${cores - 1}`, String(process.pid)]);
    }
}

// Tests need no debugger: without debug info the many test binaries link several times faster.
process.env.CARGO_PROFILE_DEV_DEBUG ??= '0';
process.env.CARGO_PROFILE_TEST_DEBUG ??= '0';

// With sccache installed, every checkout, preset and worktree shares one cache of compiled crates, so
// a fresh worktree or a preset compiles only what changed anywhere. Incremental builds can't be
// cached, so they're off while it's on. CI_SCCACHE=0 builds without it.
const sccache =
    process.env.CI_SCCACHE !== '0' &&
    !process.env.RUSTC_WRAPPER &&
    spawnSync('sccache --version', { stdio: 'ignore', shell: true }).status === 0;
if (sccache) {
    process.env.RUSTC_WRAPPER = 'sccache';
    process.env.CARGO_INCREMENTAL = '0';
    process.env.SCCACHE_CACHE_SIZE ??= '20G';
}

const args = process.argv.slice(2);
/**
 * The presets the `presets` job checks. The two without the admin module run the tests, which
 * catches a missing `#[cfg(module = …)]`; blog and site only build, so they wait for `--full`
 * (or `preset:blog` and `preset:site` by name).
 */
const CHECKED_PRESETS = args.includes('--full') ? PRESETS : NO_ADMIN;
const baseIndex = args.indexOf('--base');
const base = baseIndex >= 0 ? args[baseIndex + 1] : null;
// A unit is one or more jobs run one after the other in a process of its own (`--unit rust`).
const unitIndex = args.indexOf('--unit');
const valueIndexes = [baseIndex, unitIndex].filter((index) => index >= 0).map((index) => index + 1);
const named = args.filter((arg, index) => !arg.startsWith('--') && !valueIndexes.includes(index));
const rerun = args.includes('--failed');
const changedOnly = named.length === 0 && !rerun && !args.includes('--full') && !args.includes('--all');
/** What `rust` tests: everything, unless the plan for the changes narrowed it. */
let rustTests = 'all';
const jobs =
    unitIndex >= 0
        ? args[unitIndex + 1].split('+')
        : rerun
          ? failedLastTime()
          : named.length > 0
            ? named
            : changedOnly
              ? plannedJobs()
              : args.includes('--full')
                ? FULL
                : DEFAULT;

const unknown = jobs.filter(
    (job) => !JOBS.includes(job) && job !== 'round-trip' && !PRESETS.some((preset) => job === `preset:${preset}`),
);
if (unknown.length > 0) {
    fail(`Unknown job: ${unknown.join(', ')}. Jobs: ${JOBS.join(', ')}.`);
}

if (unitIndex >= 0) {
    if (process.env.CI_RUST_TESTS) rustTests = fromJson(process.env.CI_RUST_TESTS);
    for (const step of jobs) {
        heading(step);
        stepFunction(step)();
    }
    process.exit(0);
}

const started = Date.now();
const units = unitsOf(jobs);
if (units.length === 1) {
    // Recorded as failed until it passes: a failure exits on the spot.
    remember(units.map((unit) => unit.join('+')));
    for (const step of units[0]) {
        heading(step);
        stepFunction(step)();
    }
    remember([]);
} else {
    await parallel(units);
}
console.log(`\nCI passed: ${jobs.join(', ')} (${seconds(started)}s)`);
if (sccache && unitIndex < 0) cacheStats();

/** How much compiling the shared cache has saved. */
function cacheStats() {
    const result = spawnSync('sccache --show-stats --stats-format json', { encoding: 'utf8', shell: true });
    if (result.status !== 0) return;
    try {
        const { stats } = JSON.parse(result.stdout);
        const total = (counts) => Object.values(counts).reduce((sum, n) => sum + n, 0);
        console.log(
            `sccache: ${total(stats.cache_hits.counts)} crates from the cache, ${total(stats.cache_misses.counts)} compiled, since its server started`,
        );
    } catch {
        // Another sccache version's stats: nothing to report.
    }
}

// The jobs grouped into what can run at the same time: e2e after the frontend build it shares, and
// each preset on its own, since each has its own checkout.
function unitsOf(list) {
    const units = [];
    for (const job of list) {
        if (job === 'e2e' && list.includes('frontend')) continue;
        // Both regenerate the generated files in this checkout and compare them with a snapshot, so
        // side by side each would see the other's half-written files.
        if (job === 'quick' && list.includes('rust')) continue;
        if (job === 'frontend' && list.includes('e2e')) units.push(['frontend', 'e2e']);
        else if (job === 'rust' && list.includes('quick')) units.push(['rust', 'quick']);
        else if (job === 'presets')
            units.push(...CHECKED_PRESETS.map((preset) => [`preset:${preset}`]), ['round-trip']);
        else units.push([job]);
    }
    return units;
}

async function parallel(units) {
    mkdirSync(LOGS, { recursive: true });
    // The slowest first (each throwaway checkout builds the app again), so the slots stay busy.
    const slow = (name) => /^(preset|scaffold|round-trip|ui-kits|registry)/.test(name);
    const names = units.map((unit) => unit.join('+')).sort((a, b) => Number(slow(b)) - Number(slow(a)));
    console.log(`Running ${names.join(', ')}, ${AT_ONCE} at a time on ${CORES} cores; logs in ${LOGS}.`);
    const children = new Set();
    const share = String(Math.max(1, Math.floor(CORES / AT_ONCE)));
    const env = {
        ...process.env,
        CI_RUST_TESTS: rustTests === 'all' ? '' : toJson(rustTests),
        CARGO_BUILD_JOBS: share,
        RUST_TEST_THREADS: share,
    };
    let free = AT_ONCE;
    const waiting = [];
    const slot = () => (free > 0 ? (free--, Promise.resolve()) : new Promise((go) => waiting.push(go)));
    const release = () => (waiting.length > 0 ? waiting.shift()() : free++);
    const runs = names.map(
        (name) =>
            new Promise((done) =>
                slot().then(() => {
                    const log = join(LOGS, `${name.replaceAll(':', '-')}.log`);
                    const out = openSync(log, 'w');
                    const start = Date.now();
                    const child = spawn(process.execPath, [join(ROOT, 'scripts', 'ci.mjs'), '--unit', name], {
                        stdio: ['ignore', out, out],
                        env,
                    });
                    children.add(child);
                    child.on('exit', (code) => {
                        children.delete(child);
                        release();
                        done({ name, log, ok: code === 0, time: seconds(start) });
                    });
                }),
            ),
    );
    // Reported as each finishes. A failure stops the others only with --fail-fast; otherwise they
    // finish, and the failures are listed again at the end.
    const failed = [];
    const passed = new Set();
    await Promise.all(
        runs.map((run) =>
            run.then((result) => {
                if (result.ok) {
                    passed.add(result.name);
                    console.log(`  ok  ${result.name} (${result.time}s)`);
                    return;
                }
                failed.push(result.name);
                const lines = readFileSync(result.log, 'utf8').trimEnd().split(/\r?\n/);
                console.log(`\n  failed  ${result.name} (${result.time}s), the end of ${result.log}:\n`);
                console.log(lines.slice(-60).join('\n'));
                if (args.includes('--fail-fast')) {
                    for (const child of children) stop(child);
                    // The stopped jobs didn't pass either.
                    remember(names.filter((name) => !passed.has(name)));
                    fail(`${result.name} failed.`);
                }
            }),
        ),
    );
    remember(failed);
    if (failed.length > 0) {
        fail(
            `${failed.join(', ')} failed. \`npm run ci -- --failed\` runs just ${failed.length === 1 ? 'that' : 'those'} again.`,
        );
    }
}

/** Records which units failed (and the tests `rust` ran), for `--failed`. */
function remember(failedUnits) {
    mkdirSync(LOGS, { recursive: true });
    writeFileSync(
        LAST_RUN,
        `${JSON.stringify({ failed: failedUnits, rustTests: rustTests === 'all' ? 'all' : JSON.parse(toJson(rustTests)) }, null, 4)}\n`,
    );
}

/** The jobs of the units that failed last time, and the tests `rust` ran then. */
function failedLastTime() {
    const last = existsSync(LAST_RUN) ? JSON.parse(readFileSync(LAST_RUN, 'utf8')) : null;
    if (!last || last.failed.length === 0) {
        console.log(last ? 'Nothing failed last time.' : 'No CI run recorded yet: run `npm run ci` first.');
        process.exit(0);
    }
    if (last.rustTests !== 'all') rustTests = fromJson(JSON.stringify(last.rustTests));
    return [...new Set(last.failed.flatMap((unit) => unit.split('+')))];
}

function stop(child) {
    if (process.platform === 'win32') spawnSync('taskkill', ['/pid', String(child.pid), '/T', '/F']);
    else child.kill('SIGTERM');
}

function toJson(tests) {
    return JSON.stringify(Object.fromEntries(Object.entries(tests).map(([key, set]) => [key, [...set]])));
}

function fromJson(json) {
    return Object.fromEntries(Object.entries(JSON.parse(json)).map(([key, list]) => [key, new Set(list)]));
}

function seconds(since) {
    return Math.round((Date.now() - since) / 1000);
}

function rust(cwd = '.') {
    // Taken first: the tests also write the generated types (ts-rs), which would hide stale ones.
    const before = snapshot(GENERATED, cwd);
    run('cargo', ['fmt', '--check'], cwd);
    clippy(cwd);
    // On PostgreSQL, what sites run in production, when Docker is here (CI_DATABASE=sqlite keeps
    // SQLite). The presets test on SQLite, so a full run covers both.
    if (process.env.CI_DATABASE !== 'sqlite' && hasDocker()) {
        process.env.TEST_DATABASE_URL = testPostgres();
        console.log(`\nTesting on PostgreSQL: ${process.env.TEST_DATABASE_URL}`);
    }
    if (rustTests === 'all') {
        cargoTest(['--locked'], cwd);
    } else {
        const { targets, modules, crates } = rustTests;
        if (crates.size > 0) {
            cargoTest(['--locked', ...[...crates].flatMap((crate) => ['-p', crate])], cwd);
        }
        if (targets.size > 0) {
            cargoTest(['--locked', ...[...targets].flatMap((target) => ['--test', target])], cwd);
        }
        if (modules.size > 0) {
            cargoTest(['--locked', '--test', 'modules', '--', ...[...modules].map((module) => `${module}::`)], cwd);
        }
    }
    generated(cwd, before);
}

// The jobs the changes since `base` need, with the Rust tests narrowed to the ones they touch.
function plannedJobs() {
    const from = base ?? (git(['rev-parse', '--verify', '--quiet', 'origin/main'], '.', true) ? 'origin/main' : 'main');
    const mergeBase = git(['merge-base', from, 'HEAD']).trim();
    const files = new Set(
        [
            ...git(['diff', '--name-only', mergeBase, 'HEAD']).split('\n'),
            ...git(['diff', '--name-only', 'HEAD']).split('\n'),
            ...git(['ls-files', '--others', '--exclude-standard']).split('\n'),
        ].filter(Boolean),
    );
    const plan = planFor([...files]);
    rustTests = plan.rustTests;

    heading(`changes since ${from} (${files.size} file(s))`);
    for (const reason of plan.reasons) console.log(`  ${reason}`);
    const planned = [...DEFAULT, 'ui-kits', 'restore-drill'].filter((job) => plan.jobs.has(job));
    if (rustTests !== 'all' && planned.includes('rust')) {
        const { targets, modules, crates } = rustTests;
        console.log(
            `  Rust tests: ${[...targets]
                .map((t) => `--test ${t}`)
                .concat(
                    [...modules].map((m) => `modules/${m}`),
                    [...crates],
                )
                .join(', ')}`,
        );
    }
    console.log(planned.length > 0 ? `  Jobs: ${planned.join(', ')}` : '  Nothing to check.');
    if (args.includes('--plan')) {
        // The pull request workflow's later jobs run `--unit <job>` with these.
        if (process.env.GITHUB_OUTPUT) {
            appendFileSync(
                process.env.GITHUB_OUTPUT,
                `jobs=${JSON.stringify(planned)}\nrust-tests=${rustTests === 'all' ? '' : toJson(rustTests)}\n`,
            );
        }
        process.exit(0);
    }
    // Formatting, lint, translations and generated files are quick, so they always run.
    return planned.length > 0 ? planned : ['quick'];
}

// What a push most often gets wrong, in a minute or two instead of the whole of CI.
function quick() {
    run('cargo', ['fmt', '--check']);
    run('npm', ['run', 'check']);
    run('npm', ['run', 'test:scripts']);
    run('npm', ['run', 'translations:check']);
    generated();
}

// Compared with the files before generating, not with the last commit, so uncommitted work passes
// when its generated files are current.
function generated(cwd = '.', before = snapshot(GENERATED, cwd)) {
    run('node', ['scripts/generate-types.mjs'], cwd);
    run('node', ['scripts/generate-routes.mjs'], cwd);
    run('node', ['scripts/generate-module-docs.mjs'], cwd);
    run('node', ['scripts/railway-dockerfiles.mjs'], cwd);
    if (snapshot(GENERATED, cwd) !== before) {
        spawnSync('git', ['diff', '--', ...GENERATED], { cwd, stdio: 'inherit' });
        fail(
            'The generated types, routes, module docs or Railway Dockerfiles were out of date: they are updated now, so review and commit them.',
        );
    }
}

// What git sees in these paths: status plus the diff against HEAD.
function snapshot(paths, cwd) {
    return git(['status', '--porcelain', '--', ...paths], cwd) + git(['diff', 'HEAD', '--', ...paths], cwd);
}

function frontend(cwd = '.') {
    // First: the build writes Nuxt UI's auto-import types the checks rely on.
    run('npm', ['run', 'build:ssr'], cwd);
    run('npm', ['run', 'check'], cwd);
    run('npm', ['run', 'types:check'], cwd);
    run('npm', ['run', 'translations:check'], cwd);
}

function audit() {
    run('cargo', ['deny', 'check', 'advisories']);
    run('npm', ['run', 'audit']);
}

// A backup restores every row (scripts/restore-drill.mjs): on PostgreSQL when Docker is here, as
// production runs, otherwise on SQLite.
function restoreDrill() {
    run('npm', [
        'run',
        'drill:restore',
        ...(process.env.CI_DATABASE !== 'sqlite' && hasDocker() ? ['--', '--postgres'] : []),
    ]);
}

function e2e() {
    if (!jobs.includes('frontend')) {
        run('npm', ['run', 'build:ssr']);
    }
    process.env.E2E_PORT ??= String(freeE2ePort());
    run('npm', ['run', 'test:e2e']);
}

/** The first of 8040, 8050, 8060… whose site, admin and SSR ports (+0, +1, +5700) are all free. */
function freeE2ePort() {
    const probe = `
        const net = require('node:net');
        const freeOn = (port, host) => new Promise((done) => {
            const server = net.createServer().once('error', () => done(false));
            server.listen(port, host, () => server.close(() => done(true)));
        });
        const free = async (port) => (await freeOn(port, '127.0.0.1')) && (await freeOn(port, '0.0.0.0'));
        (async () => {
            for (let base = 8040; base < 8240; base += 10) {
                if ((await free(base)) && (await free(base + 1)) && (await free(base + 5700))) {
                    return console.log(base);
                }
            }
            console.log(8040);
        })();`;
    const result = spawnSync(process.execPath, ['-e', probe], { encoding: 'utf8' });
    return Number(result.stdout.trim()) || 8040;
}

// `npm run make:resource` must keep producing code that builds and passes its tests.
function scaffold() {
    throwaway('scaffold', (dir) => {
        run(
            'npm',
            ['run', 'make:resource', '--', 'widgets', 'name:string', 'notes:text?', 'done:bool', 'count:int?'],
            dir,
        );
        clippy(dir);
        cargoTest(['--locked', '--test', 'widgets'], dir);
        frontend(dir);

        // A new plugin, with code and without, packs as it is.
        run('npm', ['run', 'make:plugin', '--', 'ci-notes'], dir);
        const plugin = join(dir, 'plugins', 'ci-notes');
        run('cargo', ['build', '--release', '--target', 'wasm32-unknown-unknown', '--target-dir', 'target'], plugin);
        const wasm = 'plugins/ci-notes/target/wasm32-unknown-unknown/release/ci_notes.wasm';
        run('cargo', ['run', '--locked', '--', 'plugins:pack', 'plugins/ci-notes', '--code', wasm], dir);
        run('npm', ['run', 'make:plugin', '--', 'ci-plain', '--no-code'], dir);
        run('cargo', ['run', '--locked', '--', 'plugins:pack', 'plugins/ci-plain'], dir);
    });
}

// The site builds, lints and type-checks with each UI kit, not only the one in cms.ui.json (which the
// frontend job covers).
function uiKits() {
    throwaway('ui-kits', (dir) => {
        for (const kit of Object.keys(KITS).filter((kit) => kit !== currentKit(dir))) {
            heading(`ui kit ${kit}`);
            run('npm', ['run', 'ui:set', '--', kit], dir);
            frontend(dir);
        }
    });
}

// Every module in modules.registry.json made for this CMS version installs, builds and passes its
// tests, so a release (which runs --full) is checked against them all. One whose `cms` range leaves
// this version out (made for the last major, say) is skipped and named. Not --locked: they add crates.
function registry() {
    const entries = registered(ROOT);
    if (entries.length === 0) {
        console.log('modules.registry.json lists no modules.');
        return;
    }
    throwaway('registry', (dir) => {
        const version = cmsVersion(dir);
        const fitting = entries.filter(({ name, source, commit }) => {
            fetchModule(dir, source, { commit, name });
            const folder = join(dir, 'modules', name);
            const { cms } = JSON.parse(readFileSync(join(folder, 'module.json'), 'utf8'));
            rmSync(folder, { recursive: true, force: true });
            const fits = compatible(cms, version);
            if (!fits) console.log(`Skipped registry module ${name}: it needs CMS ${cms}, and this is ${version}.`);
            return fits;
        });
        if (fitting.length === 0) return;
        for (const { name, source } of fitting) {
            heading(`registry module ${name} (${source})`);
            run('npm', ['run', 'module:add', '--', name], dir);
        }
        run('cargo', ['clippy', '--all-targets', '--', '-D', 'warnings'], dir);
        cargoTest(['--test', 'modules', '--', ...fitting.map(({ name }) => `${name}::`)], dir);
        frontend(dir);
    });
}

// Each checked preset sets up, builds and passes its tests; removing every module and adding them
// back restores the committed files.
function presets() {
    for (const preset of CHECKED_PRESETS) {
        heading(`preset ${preset}`);
        runPreset(preset);
    }
    heading('round trip');
    roundTrip();
}

function runPreset(preset) {
    throwaway(`preset-${preset}`, (dir) => {
        run('npm', ['run', 'setup', '--', '--yes', '--preset', preset], dir);
        clippy(dir);
        // The main job runs every test with every module. Only a preset covers a site without the
        // admin module: the kernel alone (minimal), and modules without it (headless). The others
        // need only build.
        if (NO_ADMIN.includes(preset)) cargoTest(['--locked'], dir);
        frontend(dir);
    });
}

// Removing every module and adding them back restores the committed files. A checkout of its own,
// so it runs alongside the minimal preset's tests rather than after them.
function roundTrip() {
    throwaway('round-trip', (dir) => {
        run('npm', ['run', 'module:preset', '--', 'minimal'], dir);
        // All at once: one regeneration instead of one per module, the same files either way.
        const committed = JSON.parse(git(['show', 'HEAD:cms.modules.json'], dir)).modules;
        run('npm', ['run', 'module:set', '--', committed.join(',')], dir);
        unchanged(
            ['cms.modules.json', '.env.example', 'resources/js/shared'],
            "Removing and adding the modules back doesn't restore the committed files.",
            dir,
        );
    });
}

function stepFunction(step) {
    if (step.startsWith('preset:')) return () => runPreset(step.slice('preset:'.length));
    if (step === 'round-trip') return roundTrip;
    return {
        rust: () => rust(),
        frontend: () => frontend(),
        audit,
        e2e,
        scaffold,
        presets,
        'ui-kits': uiKits,
        registry,
        'restore-drill': restoreDrill,
        quick,
    }[step];
}

function clippy(cwd) {
    run('cargo', ['clippy', '--all-targets', '--locked', '--', '-D', 'warnings'], cwd);
}

// A clean checkout of HEAD with its own .env and node_modules, removed afterwards. Its path and its
// Cargo target folder (target/ci-build/<name>) stay the same from run to run, so the next run
// compiles only what changed. The path is per checkout: two worktrees running CI at once would
// otherwise remove each other's.
function throwaway(name, work) {
    const checkout = createHash('sha256').update(ROOT).digest('hex').slice(0, 8);
    const dir = join(tmpdir(), 'cms-ci', checkout, name);
    if (existsSync(dir)) {
        git(['worktree', 'remove', '--force', dir], ROOT, true);
        rmSync(dir, { recursive: true, force: true });
    }
    // Left over from a run that was stopped: git still lists it, maybe locked.
    git(['worktree', 'unlock', dir], ROOT, true);
    git(['worktree', 'remove', '--force', '--force', dir], ROOT, true);
    git(['worktree', 'prune'], ROOT, true);
    git(['worktree', 'add', '--detach', dir, 'HEAD'], ROOT);
    targets.set(dir, join(ROOT, 'target', 'ci-build', name));
    try {
        const env = readFileSync(join(dir, '.env.example'), 'utf8');
        // What `key:generate` writes, without building the app to run it.
        const key = `base64:${randomBytes(32).toString('base64')}`;
        writeFileSync(join(dir, '.env'), env.replace(/^APP_KEY=.*$/m, `APP_KEY=${key}`));
        // Its own packages: Nuxt UI writes the types it generates for the bundle into node_modules.
        run('npm', ['ci', '--prefer-offline', '--no-audit', '--no-fund'], dir);
        work(dir);
    } finally {
        git(['worktree', 'remove', '--force', dir], ROOT);
    }
}

function unchanged(paths, message, cwd = '.') {
    const changed = git(['status', '--porcelain', '--', ...paths], cwd);
    if (changed.trim() !== '') {
        console.error(changed);
        spawnSync('git', ['diff', '--', ...paths], { cwd, stdio: 'inherit' });
        fail(message);
    }
}

function git(gitArgs, cwd = '.', quiet = false) {
    const result = spawnSync('git', gitArgs, { cwd, encoding: 'utf8' });
    if (result.status !== 0) {
        if (quiet) return '';
        fail(`git ${gitArgs.join(' ')}: ${result.stderr.trim()}`);
    }
    return result.stdout;
}

/**
 * `cargo test <args>`, every test binary even after one fails, and once more for the tests that
 * only failed to claim a test database at boot (scripts/lib/test-retry.mjs). Filters after `--`
 * are replaced by the failed tests' exact names.
 */
function cargoTest(args, cwd = '.') {
    const split = args.indexOf('--');
    const selection = split === -1 ? args : args.slice(0, split);
    if (run('cargo', ['test', '--no-fail-fast', ...args], cwd, { tolerate: true })) return;
    const names = bootLockFailures(lastOutput);
    if (!names) fail(`cargo test ${args.join(' ')} failed.`);
    console.log(
        `\n${names.length} test(s) failed only because SQLite was still busy with an earlier test's database (see scripts/lib/test-retry.mjs); running them again: ${names.join(', ')}`,
    );
    run('cargo', ['test', ...selection, '--', '--exact', ...names], cwd);
}

/**
 * Runs a command, failing CI if it fails. With `tolerate`, returns whether it succeeded instead, and
 * keeps what it printed in `lastOutput` (shown as well, once it ends).
 */
function run(command, commandArgs, cwd = '.', { tolerate = false } = {}) {
    console.log(`\n$ ${command} ${commandArgs.join(' ')}${cwd === '.' ? '' : `   (in ${cwd})`}`);
    // Both the target and the build folder: the build folder otherwise sits in the throwaway checkout,
    // in the temp folder, and every run would rebuild everything there.
    const target = targets.get(cwd);
    const env = target
        ? { ...process.env, CARGO_TARGET_DIR: target, CARGO_BUILD_BUILD_DIR: join(target, 'build') }
        : process.env;
    // Windows needs a shell to find npm.cmd and npx.cmd. Node warns (DEP0190) about passing an
    // argument list with a shell, so there it gets one quoted command line instead.
    // Kept output goes to a file, both streams in the order they were written.
    const kept = tolerate ? join(tmpdir(), `cms-ci-${randomBytes(6).toString('hex')}.log`) : null;
    const out = kept ? openSync(kept, 'w') : 'inherit';
    const stdio = ['inherit', out, out];
    const result =
        process.platform === 'win32'
            ? spawnSync([command, ...commandArgs].map(quoted).join(' '), { cwd, env, stdio, shell: true })
            : spawnSync(command, commandArgs, { cwd, env, stdio });
    if (kept) {
        closeSync(out);
        lastOutput = readFileSync(kept, 'utf8');
        rmSync(kept, { force: true });
        process.stdout.write(lastOutput);
        return result.status === 0;
    }
    if (result.status !== 0) {
        fail(`${command} ${commandArgs.join(' ')} failed.`);
    }
}

function quoted(arg) {
    return /^[\w@%+=:,./-]+$/.test(arg) ? arg : `"${arg.replaceAll('"', '\\"')}"`;
}

function heading(title) {
    console.log(`\n=== ${title} ===`);
}

function fail(message) {
    console.error(`\nCI failed: ${message}`);
    process.exit(1);
}
