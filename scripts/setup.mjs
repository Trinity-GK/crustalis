// Sets up a site: `npm run setup` asks which preset to start from (scripts/lib/presets.mjs), or
// `npm run setup -- --preset blog --with forms,newsletter` for scripts and CI. It makes a .env with a
// fresh APP_KEY if there is none, installs the preset's modules (and what they require), adds any
// `--with` modules, and runs the migrations unless `--no-migrate`. Safe to run again: it never
// overwrites an existing .env, and modules can be changed later with `npm run module:add`/`remove`.

import { execFileSync } from 'node:child_process';
import { copyFileSync, existsSync } from 'node:fs';
import { join } from 'node:path';
import { createInterface } from 'node:readline/promises';
import { PRESETS } from './lib/presets.mjs';

const root = process.cwd();
const args = process.argv.slice(2);

function option(name) {
    const at = args.indexOf(`--${name}`);
    return at === -1 ? undefined : args[at + 1];
}

function run(command, commandArgs) {
    console.log(`\n> ${[command, ...commandArgs].join(' ')}`);
    execFileSync(command, commandArgs, { stdio: 'inherit' });
}

async function choosePreset() {
    const given = option('preset');
    if (given) return given;
    const names = Object.keys(PRESETS);
    if (!process.stdin.isTTY) return 'site';

    console.log('Which modules should this site start with? You can add or remove any of them later.\n');
    names.forEach((name, index) => console.log(`  ${index + 1}. ${name}: ${PRESETS[name].description}`));
    const prompt = createInterface({ input: process.stdin, output: process.stdout });
    const answer = (await prompt.question(`\nPreset [1-${names.length}, or a name; default site]: `)).trim();
    prompt.close();
    if (answer === '') return 'site';
    return names[Number(answer) - 1] ?? answer;
}

const preset = await choosePreset();
if (!PRESETS[preset]) {
    console.error(`There's no preset "${preset}". Choose one of: ${Object.keys(PRESETS).join(', ')}.`);
    process.exit(1);
}

if (!existsSync(join(root, '.env'))) {
    copyFileSync(join(root, '.env.example'), join(root, '.env'));
    console.log('Made .env from .env.example.');
    run('cargo', ['run', '--quiet', '--', 'key:generate']);
}

run(process.execPath, [join('scripts', 'modules.mjs'), 'preset', preset]);
for (const module of (option('with') ?? '').split(',').filter(Boolean)) {
    run(process.execPath, [join('scripts', 'modules.mjs'), 'add', module]);
}

if (!args.includes('--no-migrate')) {
    run('cargo', ['run', '--quiet', '--', 'migrate']);
}

console.log(`
Ready, with the "${preset}" preset. Next:
  cargo run -- user:create-admin    # your first admin account
  npm run dev                       # site at http://127.0.0.1:8000, admin at http://localhost:8001
Change modules any time with npm run module:list, module:add <name> and module:remove <name>.`);
