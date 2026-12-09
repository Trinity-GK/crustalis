// Switches modules on and off: `npm run module:list`, `npm run module:add <name>` and
// `npm run module:remove <name>`. A module is a crate in modules/ (see docs/modules.md); adding it
// lists it in cms.modules.json, which both the Rust build (build.rs) and Vite read, makes it a
// dependency of the site in Cargo.toml, and appends its settings to .env.example. Removing reverses
// all three and leaves the folder, so it can be added again.

import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { LIST, available, cmsVersion, compatible, installed, listed, manifest } from './lib/modules.mjs';

const root = process.cwd();
const [command, name] = process.argv.slice(2);

function writeList(names) {
    writeFileSync(join(root, LIST), `${JSON.stringify({ modules: names }, null, 4)}\n`);
}

function envBlock(data) {
    const entries = Object.entries(data.env ?? {});
    if (entries.length === 0) return '';
    const lines = [`# --- module: ${data.name} ---`];
    for (const [key, setting] of entries) {
        lines.push(`# ${setting.description}`, `${key}=${setting.default}`);
    }
    lines.push(`# --- end module: ${data.name} ---`);
    return lines.join('\n');
}

function updateEnvExample(data, add) {
    const path = join(root, '.env.example');
    if (!existsSync(path)) return;
    const source = readFileSync(path, 'utf8');
    const newline = source.includes('\r\n') ? '\r\n' : '\n';
    const text = source.replaceAll('\r\n', '\n');
    const block = new RegExp(`\\n*# --- module: ${data.name} ---\\n[\\s\\S]*?# --- end module: ${data.name} ---\\n?`);
    let next = text.replace(block, '\n');
    if (add && envBlock(data)) {
        next = `${next.trimEnd()}\n\n${envBlock(data)}\n`;
    }
    if (next !== text) {
        writeFileSync(path, next.replaceAll('\n', newline));
        console.log(`${add ? 'Added' : 'Removed'} its settings ${add ? 'to' : 'from'} .env.example.`);
    }
}

function regenerate() {
    for (const script of ['generate-types.mjs', 'generate-routes.mjs']) {
        console.log(`Running scripts/${script}…`);
        execFileSync(process.execPath, [join(root, 'scripts', script)], { stdio: 'inherit' });
    }
}

/** The site's module dependencies, between the `# modules-begin` and `# modules-end` lines. */
function syncCargo(names) {
    const path = join(root, 'Cargo.toml');
    const source = readFileSync(path, 'utf8');
    const newline = source.includes('\r\n') ? '\r\n' : '\n';
    const text = source.replaceAll('\r\n', '\n');
    const block = /# modules-begin\n[\s\S]*?# modules-end/;
    if (!block.test(text)) {
        console.error('Cargo.toml has no `# modules-begin` / `# modules-end` block for the module dependencies.');
        process.exit(1);
    }
    const lines = names.map((module) => `cms-module-${module} = { path = "modules/${module}" }`);
    const next = text.replace(block, ['# modules-begin', ...lines, '# modules-end'].join('\n'));
    if (next !== text) writeFileSync(path, next.replaceAll('\n', newline));
}

/** Formats the JSON this script wrote the way `npm run check` expects. */
function format() {
    const vp = join(root, 'node_modules', 'vite-plus', 'bin', 'vp');
    if (existsSync(vp)) {
        execFileSync(process.execPath, [vp, 'fmt', LIST, 'tsconfig.json'], { stdio: 'ignore' });
    }
}

/** Type-checks only installed modules: a removed module's pages name routes that no longer exist. */
function syncTsconfig(names) {
    const path = join(root, 'tsconfig.json');
    const config = JSON.parse(readFileSync(path, 'utf8'));
    const core = config.include.filter((entry) => !entry.startsWith('modules/'));
    const at = core.indexOf('resources/js/**/*.vue') + 1;
    const modules = names.flatMap((module) => [
        `modules/${module}/resources/js/**/*.ts`,
        `modules/${module}/resources/js/**/*.vue`,
    ]);
    config.include = [...core.slice(0, at), ...modules, ...core.slice(at)];
    writeFileSync(path, `${JSON.stringify(config, null, 4)}\n`);
}

function requireName() {
    if (!name) {
        console.error(`Usage: npm run module:${command} <name>`);
        process.exit(1);
    }
}

try {
    switch (command) {
        case 'list': {
            const on = new Set(listed(root));
            const version = cmsVersion(root);
            for (const module of available(root)) {
                const data = manifest(root, module);
                const state = on.has(module) ? 'installed' : 'available';
                const fits = compatible(data.cms, version) ? '' : ` (needs CMS ${data.cms})`;
                console.log(
                    `${on.has(module) ? '●' : '○'} ${module} ${data.version}  ${state}${fits}\n    ${data.description}`,
                );
            }
            for (const missing of [...on].filter((module) => !available(root).includes(module))) {
                console.log(`✗ ${missing}  listed in ${LIST}, but modules/${missing} is missing`);
            }
            break;
        }
        case 'add': {
            requireName();
            const data = manifest(root, name);
            if (!compatible(data.cms, cmsVersion(root))) {
                throw new Error(`"${name}" needs CMS ${data.cms}, but this is ${cmsVersion(root)}.`);
            }
            const names = listed(root);
            if (names.includes(name)) {
                console.log(`"${name}" is already installed.`);
                break;
            }
            writeList([...names, name]);
            syncCargo([...names, name]);
            installed(root);
            syncTsconfig([...names, name]);
            format();
            updateEnvExample(data, true);
            regenerate();
            console.log(`Installed "${name}". Restart \`npm run dev\` to load it.`);
            break;
        }
        case 'remove': {
            requireName();
            const names = listed(root);
            if (!names.includes(name)) {
                console.log(`"${name}" isn't installed.`);
                break;
            }
            const data = manifest(root, name);
            writeList(names.filter((module) => module !== name));
            syncCargo(names.filter((module) => module !== name));
            syncTsconfig(names.filter((module) => module !== name));
            format();
            updateEnvExample(data, false);
            regenerate();
            if (data.tables?.length) {
                console.log(`Its tables stay in the database (migrations only go forward): ${data.tables.join(', ')}.`);
            }
            console.log(
                `Removed "${name}". Its folder stays in modules/${name}; add it back with npm run module:add ${name}.`,
            );
            break;
        }
        default:
            console.error('Usage: npm run module:list | module:add <name> | module:remove <name>');
            process.exit(1);
    }
} catch (error) {
    console.error(error instanceof Error ? error.message : error);
    process.exit(1);
}
