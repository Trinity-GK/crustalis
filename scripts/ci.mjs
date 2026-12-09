// CI on this machine (`npm run ci`): the jobs of .github/workflows/ci.yml, run in order, stopping at
// the first failure. GitHub Actions only runs when started by hand.
//
//   npm run ci                      rust, frontend, audit and e2e
//   npm run ci -- rust frontend     only the jobs named
//   npm run ci -- --full            also scaffold and the presets, in a throwaway worktree of HEAD
//   npm run ci -- quick             the checks the pre-push hook runs (.githooks/pre-push)
//
// Jobs: rust, frontend, audit, e2e, scaffold, presets, quick.

import { spawnSync } from 'node:child_process';
import { copyFileSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const DEFAULT = ['rust', 'frontend', 'audit', 'e2e'];
const FULL = [...DEFAULT, 'scaffold', 'presets'];
const JOBS = [...FULL, 'quick'];
const PRESETS = ['minimal', 'blog', 'site'];

const args = process.argv.slice(2);
const named = args.filter((arg) => !arg.startsWith('--'));
const jobs = named.length > 0 ? named : args.includes('--full') ? FULL : DEFAULT;

const unknown = jobs.filter((job) => !JOBS.includes(job));
if (unknown.length > 0) {
    fail(`Unknown job: ${unknown.join(', ')}. Jobs: ${JOBS.join(', ')}.`);
}

const started = Date.now();
for (const job of jobs) {
    heading(job);
    jobFunction(job)();
}
console.log(`\nCI passed: ${jobs.join(', ')} (${Math.round((Date.now() - started) / 1000)}s)`);

function rust(cwd = '.') {
    run('cargo', ['fmt', '--check'], cwd);
    clippy(cwd);
    run('cargo', ['test', '--locked'], cwd);
    generated(cwd);
}

// What a push most often gets wrong, in a minute or two instead of the whole of CI.
function quick() {
    run('cargo', ['fmt', '--check']);
    run('npm', ['run', 'check']);
    run('npm', ['run', 'translations:check']);
    generated();
}

// Compared with the files before generating, not with the last commit, so uncommitted work passes
// when its generated files are current.
function generated(cwd = '.') {
    const before = snapshot(['resources/js/shared'], cwd);
    run('node', ['scripts/generate-types.mjs'], cwd);
    run('node', ['scripts/generate-routes.mjs'], cwd);
    if (snapshot(['resources/js/shared'], cwd) !== before) {
        spawnSync('git', ['diff', '--', 'resources/js/shared'], { cwd, stdio: 'inherit' });
        fail('The generated types or routes were out of date: they are updated now, so review and commit them.');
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

function e2e() {
    if (!jobs.includes('frontend')) {
        run('npm', ['run', 'build:ssr']);
    }
    run('npm', ['run', 'test:e2e']);
}

// `npm run make:resource` must keep producing code that builds and passes its tests.
function scaffold() {
    throwaway((dir) => {
        run(
            'npm',
            ['run', 'make:resource', '--', 'widgets', 'name:string', 'notes:text?', 'done:bool', 'count:int?'],
            dir,
        );
        clippy(dir);
        run('cargo', ['test', '--locked', '--test', 'widgets'], dir);
        frontend(dir);
    });
}

// Every preset sets up, builds and passes its tests; removing every module and adding them back
// restores the committed files.
function presets() {
    for (const preset of PRESETS) {
        heading(`preset ${preset}`);
        throwaway((dir) => {
            run('npm', ['run', 'setup', '--', '--preset', preset], dir);
            clippy(dir);
            run('cargo', ['test', '--locked'], dir);
            frontend(dir);
            if (preset === 'minimal') {
                const committed = git(['show', 'HEAD:cms.modules.json'], dir);
                for (const module of JSON.parse(committed).modules) {
                    run('npm', ['run', 'module:add', '--', module], dir);
                }
                unchanged(
                    ['cms.modules.json', '.env.example', 'resources/js/shared'],
                    "Removing and adding the modules back doesn't restore the committed files.",
                    dir,
                );
            }
        });
    }
}

function jobFunction(job) {
    return { rust: () => rust(), frontend: () => frontend(), audit, e2e, scaffold, presets, quick }[job];
}

function clippy(cwd) {
    run('cargo', ['clippy', '--all-targets', '--locked', '--', '-D', 'warnings'], cwd);
}

// A clean checkout of HEAD with its own .env and node_modules, removed afterwards.
function throwaway(work) {
    const dir = mkdtempSync(join(tmpdir(), 'cms-ci-'));
    rmSync(dir, { recursive: true, force: true });
    git(['worktree', 'add', '--detach', dir, 'HEAD']);
    try {
        copyFileSync(join(dir, '.env.example'), join(dir, '.env'));
        run('npm', ['ci', '--no-audit', '--no-fund'], dir);
        run('cargo', ['run', '--quiet', '--locked', '--', 'key:generate'], dir);
        work(dir);
    } finally {
        git(['worktree', 'remove', '--force', dir]);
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

function git(gitArgs, cwd = '.') {
    const result = spawnSync('git', gitArgs, { cwd, encoding: 'utf8' });
    if (result.status !== 0) {
        fail(`git ${gitArgs.join(' ')}: ${result.stderr.trim()}`);
    }
    return result.stdout;
}

function run(command, commandArgs, cwd = '.') {
    console.log(`\n$ ${command} ${commandArgs.join(' ')}${cwd === '.' ? '' : `   (in ${cwd})`}`);
    const result = spawnSync(command, commandArgs, { cwd, stdio: 'inherit', shell: process.platform === 'win32' });
    if (result.status !== 0) {
        fail(`${command} ${commandArgs.join(' ')} failed.`);
    }
}

function heading(title) {
    console.log(`\n=== ${title} ===`);
}

function fail(message) {
    console.error(`\nCI failed: ${message}`);
    process.exit(1);
}
