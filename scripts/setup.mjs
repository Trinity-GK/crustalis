// Sets up a site: `npm run setup` asks for a preset (scripts/lib/presets.mjs), then shows every
// module with the preset's ticked, to tick or untick with space, then the UI kit for the public site
// (scripts/lib/ui.mjs). For scripts and CI: `npm run setup -- --preset blog --with forms,newsletter
// --ui primevue`, or `--modules forms,analytics` for an exact list. It makes a .env with a fresh APP_KEY if there is none, installs the modules (and what
// they require), and runs the migrations unless `--no-migrate`. Safe to run again: it never
// overwrites an existing .env, and modules can be changed later with `npm run module:add`/`remove`.

import { execFileSync } from 'node:child_process';
import { copyFileSync, existsSync } from 'node:fs';
import { join } from 'node:path';
import { available, manifest } from './lib/modules.mjs';
import { PRESETS } from './lib/presets.mjs';
import { KITS, currentKit } from './lib/ui.mjs';
import * as p from '@clack/prompts';

const root = process.cwd();
const args = process.argv.slice(2);

function option(name) {
    const at = args.indexOf(`--${name}`);
    return at === -1 ? undefined : args[at + 1];
}

function run(command, commandArgs) {
    console.log(`
> ${[command, ...commandArgs].join(' ')}`);
    execFileSync(command, commandArgs, { stdio: 'inherit' });
}

const list = (value) => (value ?? '').split(',').filter(Boolean);
const scripted =
    Boolean(option('preset') || option('modules') || option('with') || option('ui')) || !process.stdin.isTTY;

/** The prompt's answer, or a clean exit when it was cancelled with Ctrl-C. */
function answer(value) {
    if (p.isCancel(value)) {
        p.cancel('Cancelled.');
        process.exit(130);
    }
    return value;
}

if (!scripted) p.intro(' Set up the site ');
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
    console.error(`There's no preset "${preset}". Choose one of: ${Object.keys(PRESETS).join(', ')}.`);
    process.exit(1);
}

// An exact list of modules, or none to take the preset (plus `--with`) as it is.
let modules = option('modules') === undefined ? undefined : list(option('modules'));
if (!scripted) {
    const presetModules = PRESETS[preset].modules.includes('*') ? available(root) : PRESETS[preset].modules;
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
    console.error(`There's no UI kit "${kit}". Choose one of: ${Object.keys(KITS).join(', ')}.`);
    process.exit(1);
}
if (!scripted) p.outro('Installing them and setting up the database.');

if (!existsSync(join(root, '.env'))) {
    copyFileSync(join(root, '.env.example'), join(root, '.env'));
    console.log('Made .env from .env.example.');
    run('cargo', ['run', '--quiet', '--', 'key:generate']);
}

if (modules) {
    run(process.execPath, [join('scripts', 'modules.mjs'), 'set', modules.join(',')]);
} else {
    run(process.execPath, [join('scripts', 'modules.mjs'), 'preset', preset]);
    for (const module of list(option('with'))) {
        run(process.execPath, [join('scripts', 'modules.mjs'), 'add', module]);
    }
}

if (kit !== currentKit(root)) {
    run(process.execPath, [join('scripts', 'ui.mjs'), 'set', kit]);
}

if (!args.includes('--no-migrate')) {
    run('cargo', ['run', '--quiet', '--', 'migrate']);
}

console.log(`
Ready${modules ? '' : `, with the "${preset}" preset`}. Next:
  cargo run -- user:create-admin    # your first admin account
  npm run dev                       # site at http://127.0.0.1:8000, admin at http://localhost:8001
Change modules any time with npm run module:list, module:add <name> and module:remove <name>,
and the site's UI kit with npm run ui:list and ui:set <kit>.`);
