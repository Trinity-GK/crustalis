// Sets up a site: `npm run setup` first checks the tools it needs (scripts/lib/prerequisites.mjs) and
// offers to fix what's missing, then asks for a preset (scripts/lib/presets.mjs), shows every module
// with the preset's ticked, to tick or untick with space, and asks for the public site's UI kit
// (scripts/lib/ui.mjs). For scripts and CI: `npm run setup -- --preset blog --with forms,newsletter
// --ui primevue`, or `--modules forms,analytics` for an exact list; `--yes` asks nothing and stops
// with a list of what's missing instead. It installs the packages if they aren't, makes a .env with a
// fresh APP_KEY, installs the modules (and what they require), builds, writes the types and routes,
// and runs the migrations unless `--no-migrate`. Every step can run again, so after a failure
// `npm run setup` picks up where it stopped: it never overwrites an existing .env, and modules can be
// changed later with `npm run module:add`/`remove`.

import { spawnSync } from 'node:child_process';
import { randomBytes } from 'node:crypto';
import { copyFileSync, existsSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { available, listed, manifest } from './lib/modules.mjs';
import {
    NODE_VERSIONS,
    RUST_VERSION,
    checkPrerequisites,
    describe,
    detectSystem,
    ensurePrerequisites,
} from './lib/prerequisites.mjs';
import { PRESETS } from './lib/presets.mjs';
import { KITS, currentKit } from './lib/ui.mjs';

const root = process.cwd();
const args = process.argv.slice(2);

function option(name) {
    const at = args.indexOf(`--${name}`);
    return at === -1 ? undefined : args[at + 1];
}

const list = (value) => (value ?? '').split(',').filter(Boolean);
/** Whether there's someone at a terminal to ask: not with --yes, in CI or with input piped in. */
const interactive = !args.includes('--yes') && !process.env.CI && Boolean(process.stdin.isTTY);
/** Whether the choices come from options rather than questions. */
const scripted = !interactive || Boolean(option('preset') || option('modules') || option('with') || option('ui'));

const nodeVersions = JSON.parse(readFileSync(join(root, 'package.json'), 'utf8')).engines?.node ?? NODE_VERSIONS;
const rustVersion =
    /^rust-version\s*=\s*"([^"]+)"/m.exec(readFileSync(join(root, 'Cargo.toml'), 'utf8'))?.[1] ?? RUST_VERSION;

// Node first, and the packages, without which there are no prompts to show the rest with.
const system = detectSystem();
const node = checkPrerequisites({ need: ['node'], nodeVersions, system }).problems;
if (node.length > 0) {
    console.error(`${node.map(describe).join('\n')}\nThen open a new terminal and run npm run setup again.`);
    process.exit(1);
}
if (!existsSync(join(root, 'node_modules', '@clack', 'prompts'))) {
    console.log('Installing the packages first: npm install');
    try {
        run('npm', ['install', '--no-audit', '--no-fund']);
    } catch (error) {
        console.error(`${error.message}\nFix what's above, then run npm run setup again.`);
        process.exit(1);
    }
}
const p = await import('@clack/prompts');

p.intro(' Set up the site ');
const pathAdded = await ensurePrerequisites({
    prompts: p,
    interactive,
    rerun: 'npm run setup',
    need: ['git', 'node', 'rust'],
    nodeVersions,
    rustVersion,
    system,
});

/** The prompt's answer, or a clean exit when it was cancelled with Ctrl-C. */
function answer(value) {
    if (p.isCancel(value)) {
        p.cancel('Cancelled.');
        process.exit(130);
    }
    return value;
}

const preset = scripted
    ? (option('preset') ?? 'site')
    : answer(
          await p.select({
              message: 'Which preset should the site start from?',
              initialValue: 'site',
              options: Object.entries(PRESETS).map(([name, { description }]) => ({
                  value: name,
                  label: name,
                  hint: description,
              })),
          }),
      );
if (!PRESETS[preset]) {
    p.cancel(`There's no preset "${preset}". Choose one of: ${Object.keys(PRESETS).join(', ')}.`);
    process.exit(1);
}
const presetModules = PRESETS[preset].modules.includes('*') ? available(root) : PRESETS[preset].modules;

// An exact list of modules, or none to take the preset (plus `--with`) as it is.
let modules = option('modules') === undefined ? undefined : list(option('modules'));
if (!scripted) {
    modules = answer(
        await p.multiselect({
            message: 'Which modules? You can add or remove them later too.',
            required: false,
            initialValues: presetModules,
            options: available(root).map((name) => {
                const { description, requires = [] } = manifest(root, name);
                const needs = requires.length ? ` Brings ${requires.join(', ')}.` : '';
                return { value: name, label: name, hint: `${description}${needs}` };
            }),
        }),
    );
}

const kit = scripted
    ? (option('ui') ?? currentKit(root))
    : answer(
          await p.select({
              message: 'Which UI kit should the public site use? The admin always uses Nuxt UI.',
              initialValue: currentKit(root),
              options: Object.entries(KITS).map(([name, { label, description }]) => ({
                  value: name,
                  label,
                  hint: description,
              })),
          }),
      );
if (!KITS[kit]) {
    p.cancel(`There's no UI kit "${kit}". Choose one of: ${Object.keys(KITS).join(', ')}.`);
    process.exit(1);
}

// Plugins are built for wasm32, which only the plugins module needs: offered, never required.
if ((modules ?? [...presetModules, ...list(option('with'))]).includes('plugins')) {
    await ensurePrerequisites({ prompts: p, interactive, rerun: 'npm run setup', need: ['wasm'], system });
}

const envFile = join(root, '.env');
if (!existsSync(envFile)) {
    copyFileSync(join(root, '.env.example'), envFile);
    p.log.step('Made .env from .env.example.');
}
// What `cargo run -- key:generate` writes, without waiting for a build to run it.
const dotenv = readFileSync(envFile, 'utf8');
if (!/^APP_KEY=\S/m.test(dotenv)) {
    const key = `APP_KEY=base64:${randomBytes(32).toString('base64')}`;
    writeFileSync(envFile, /^APP_KEY=/m.test(dotenv) ? dotenv.replace(/^APP_KEY=.*$/m, key) : `${key}\n${dotenv}`);
    p.log.step('Made a new APP_KEY in .env.');
}

// The module and kit scripts only change files here; the build below compiles them all at once.
const noGenerate = { ...process.env, CMS_NO_GENERATE: '1' };
step('Installing the modules', () => {
    const script = join('scripts', 'modules.mjs');
    if (modules) {
        run(process.execPath, [script, 'set', modules.join(',')], noGenerate);
    } else {
        run(process.execPath, [script, 'preset', preset], noGenerate);
        for (const module of list(option('with'))) run(process.execPath, [script, 'add', module], noGenerate);
    }
    if (kit !== currentKit(root)) run(process.execPath, [join('scripts', 'ui.mjs'), 'set', kit]);
});

// The types and routes are written from the same build folder, so nothing is compiled twice.
const target = process.env.CODEGEN_TARGET_DIR ?? process.env.CARGO_TARGET_DIR ?? 'target';
const firstBuild = !existsSync(resolve(root, target, 'debug'));
step(
    firstBuild
        ? 'Building the CMS. The first build compiles every dependency, which often takes 5 to 15 minutes; later builds take seconds.'
        : 'Building the CMS',
    () => run('cargo', ['build']),
);

// Only when the modules differ from the commit, or a run stopped while writing them.
const generated = ['cms.modules.json', 'resources/js/shared', 'docs/modules', 'docs/modules.md'];
const committed = spawnSync('git', ['status', '--porcelain', '--', ...generated], { encoding: 'utf8' });
if (committed.status !== 0 || committed.stdout.trim() !== '') {
    step(
        `Writing the TypeScript types and routes for ${listed(root).length} modules. This compiles the tests once, a few more minutes the first time.`,
        () => {
            const codegen = { ...process.env, CODEGEN_TARGET_DIR: target, CODEGEN_VERBOSE: '1' };
            for (const script of ['generate-types.mjs', 'generate-routes.mjs', 'generate-module-docs.mjs']) {
                run(process.execPath, [join('scripts', script)], codegen);
            }
        },
    );
}

if (!args.includes('--no-migrate')) {
    step('Setting up the database', () => run('cargo', ['run', '--quiet', '--', 'migrate']));
}

p.note(
    [
        ...(pathAdded.length ? [`Open a new terminal first: ${pathAdded.join(', ')} isn't on its PATH yet.`, ''] : []),
        'cargo run -- user:create-admin   your first admin account',
        'npm run dev                      the site and the admin',
        '',
        'Site:  http://127.0.0.1:8000',
        ...(listed(root).includes('admin')
            ? ['Admin: http://localhost:8001/admin (it asks you to set up two-factor sign-in first)']
            : []),
    ].join('\n'),
    'Next',
);
p.outro(
    `Ready${modules ? '' : `, with the "${preset}" preset`}. Change modules with npm run module:add and module:remove, the UI kit with npm run ui:set.`,
);

/** Runs one step of the setup; when it fails, says how to go on and stops, without a stack trace. */
function step(title, work) {
    p.log.step(title);
    try {
        work();
    } catch (error) {
        p.log.error(error.message);
        p.cancel("Setup stopped. Fix what's above, then run npm run setup again: it picks up where it stopped.");
        process.exit(1);
    }
}

/** Runs a command where its output shows; throws a plain error when it's missing or fails. */
function run(command, commandArgs, env = process.env) {
    console.log(`> ${[command === process.execPath ? 'node' : command, ...commandArgs].join(' ')}`);
    // npm is a .cmd script on Windows, which only starts through a shell (its arguments here are fixed words).
    const result =
        process.platform === 'win32' && command === 'npm'
            ? spawnSync([command, ...commandArgs].join(' '), { stdio: 'inherit', shell: true, env })
            : spawnSync(command, commandArgs, { stdio: 'inherit', env });
    if (result.error?.code === 'ENOENT') throw new Error(`${command} isn't installed or isn't on the PATH.`);
    if (result.error) throw result.error;
    if (result.status !== 0) {
        throw new Error(`${[command === process.execPath ? 'node' : command, ...commandArgs].join(' ')} failed.`);
    }
}
