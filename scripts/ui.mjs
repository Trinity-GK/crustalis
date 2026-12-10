// `npm run ui:list` and `npm run ui:set <kit>`: which UI kit the public site is built with (see
// scripts/lib/ui.mjs). Setting one installs its packages, records it in cms.ui.json and points the
// type checker at its components; the next build (or the dev server, after a restart) uses it.

import { execFileSync, spawnSync } from 'node:child_process';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { KITS, UI_LIST, currentKit, kitDir } from './lib/ui.mjs';

const root = process.cwd();
const [command, kit] = process.argv.slice(2);

if (command === 'list') {
    const current = currentKit(root);
    for (const [name, { label, description }] of Object.entries(KITS)) {
        console.log(`${name === current ? '*' : ' '} ${name.padEnd(9)} ${label}: ${description}`);
    }
} else if (command === 'set' && kit) {
    if (!(kit in KITS)) {
        console.error(`"${kit}" isn't a UI kit. Choose one of: ${Object.keys(KITS).join(', ')}.`);
        process.exit(1);
    }
    install(KITS[kit].packages);
    writeFileSync(join(root, UI_LIST), `${JSON.stringify({ site: kit }, null, 4)}\n`);
    syncTsconfig(kit);
    format();
    console.log(`The site now uses ${KITS[kit].label}. Rebuild (npm run build:ssr) or restart npm run dev.`);
} else {
    console.error('Usage: npm run ui:list | npm run ui:set <kit>');
    process.exit(1);
}

/** Installs the kit's packages that aren't in package.json yet. */
function install(packages) {
    const manifest = JSON.parse(readFileSync(join(root, 'package.json'), 'utf8'));
    const name = (spec) => spec.replace(/(.)@.*$/, '$1');
    const missing = packages.filter(
        (spec) => !manifest.dependencies?.[name(spec)] && !manifest.devDependencies?.[name(spec)],
    );
    if (missing.length === 0) return;
    const npm = process.platform === 'win32' ? 'npm.cmd' : 'npm';
    const result = spawnSync(npm, ['install', '--save', ...missing], {
        stdio: 'inherit',
        shell: process.platform === 'win32',
    });
    if (result.status !== 0) process.exit(result.status ?? 1);
}

/** Points `@/site/components/ui/*` at the kit, and type-checks only its components. */
export function syncTsconfig(kit) {
    const path = join(root, 'tsconfig.json');
    const config = JSON.parse(readFileSync(path, 'utf8'));
    const { '@/*': all, ...rest } = config.compilerOptions.paths;
    delete rest['@/site/components/ui/*'];
    delete rest['@/site/ui-kit'];
    config.compilerOptions.paths = {
        '@/site/components/ui/*': [`./${kitDir(kit)}/*`],
        '@/site/ui-kit': [`./${kitDir(kit)}/setup.ts`],
        ...rest,
        '@/*': all,
    };
    config.exclude = [
        ...(config.exclude ?? []).filter((entry) => !entry.startsWith('resources/js/site/ui/')),
        ...Object.keys(KITS)
            .filter((other) => other !== kit)
            .map((other) => `${kitDir(other)}/**`),
    ];
    writeFileSync(path, `${JSON.stringify(config, null, 4)}\n`);
}

function format() {
    const vp = join(root, 'node_modules', 'vite-plus', 'bin', 'vp');
    if (existsSync(vp)) {
        execFileSync(process.execPath, [vp, 'fmt', UI_LIST, 'tsconfig.json'], { stdio: 'ignore' });
    }
}
