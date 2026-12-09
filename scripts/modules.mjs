// Switches modules on and off: `npm run module:list`, `npm run module:add <name>`,
// `npm run module:remove <name>`, `npm run module:preset <name>` (see scripts/lib/presets.mjs) and
// `npm run module:set <a,b,c>` (exactly these, plus what they require). A module is a crate in
// modules/ (see docs/modules.md); adding it lists it in cms.modules.json, which both the Rust build
// (build.rs) and Vite read, makes it a dependency of the site in Cargo.toml, and appends its
// settings to .env.example. Removing reverses
// all three and leaves the folder, so it can be added again. Adding a module adds the modules its
// manifest `requires` first; removing one that another installed module requires is refused.

import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import {
    LIST,
    additions,
    available,
    cmsVersion,
    compatible,
    dependents,
    installed,
    listed,
    manifest,
} from './lib/modules.mjs';
import { PRESETS } from './lib/presets.mjs';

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
        console.log(`${add ? 'Added' : 'Removed'} the ${data.name} settings ${add ? 'to' : 'from'} .env.example.`);
    }
}

function regenerate() {
    for (const script of ['generate-types.mjs', 'generate-routes.mjs']) {
        console.log(`Running scripts/${script}…`);
        execFileSync(process.execPath, [join(root, 'scripts', script)], { stdio: 'inherit' });
    }
}

/**
 * The site's module dependencies, between the `# modules-begin` and `# modules-end` lines, and the
 * workspace's `default-members`: the kernel, the site and the installed modules, so `cargo build`
 * and `cargo test` cover those (unit tests included) and leave removed ones alone.
 */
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
    // One line or several, as a formatter may have left it.
    const defaultMembers = /^default-members = \[[^\]]*\]$/m;
    if (!defaultMembers.test(text)) {
        console.error('Cargo.toml has no `default-members = [...]` in [workspace].');
        process.exit(1);
    }
    const lines = names.map((module) => `cms-module-${module} = { path = "modules/${module}" }`);
    const members = ['.', 'crates/cms-kernel', ...names.map((module) => `modules/${module}`)];
    const next = text
        .replace(block, ['# modules-begin', ...lines, '# modules-end'].join('\n'))
        .replace(
            defaultMembers,
            ['default-members = [', ...members.map((member) => `    ${JSON.stringify(member)},`), ']'].join('\n'),
        );
    if (next !== text) writeFileSync(path, next.replaceAll('\n', newline));
}

/** Formats the files this script wrote the way `npm run check` expects. */
function format() {
    const vp = join(root, 'node_modules', 'vite-plus', 'bin', 'vp');
    if (existsSync(vp)) {
        execFileSync(process.execPath, [vp, 'fmt', LIST, 'tsconfig.json', 'Cargo.toml'], { stdio: 'ignore' });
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

/** A preset's modules and everything they require, in install order. */
function presetModules(preset) {
    return withRequired(PRESETS[preset].modules.includes('*') ? available(root) : PRESETS[preset].modules);
}

/** `wanted` and everything they require, in install order. */
function withRequired(wanted) {
    const names = [];
    for (const module of wanted) names.push(...additions(root, module, names));
    return names;
}

/** Whether modules/<module> still has its manifest (a listed module's folder may have been deleted). */
function present(module) {
    return existsSync(join(root, 'modules', module, 'module.json'));
}

/** A module's manifest, or `null` when its folder is gone or the file can't be read (a bad merge, say). */
function readable(module) {
    try {
        return present(module) ? manifest(root, module) : null;
    } catch {
        return null;
    }
}

/**
 * Makes `names` the installed modules: the list, Cargo.toml, tsconfig.json, .env.example and the
 * generated code. Additions are checked first, so a refused change leaves the site as it was. A
 * removal isn't: taking a module away can't break the others' versions or conflicts (whether one
 * still requires it is checked before), and it must work while others are broken, say after a
 * major upgrade, or with the removed module's folder already gone.
 */
function apply(names, { check = true } = {}) {
    const before = listed(root);
    if (check) installed(root, names);
    writeList(names);
    syncCargo(names);
    syncTsconfig(names);
    format();
    for (const module of before.filter((module) => !names.includes(module))) {
        const data = readable(module);
        if (data) updateEnvExample(data, false);
    }
    for (const module of names.filter((module) => !before.includes(module)))
        updateEnvExample(manifest(root, module), true);
    regenerate();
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
            const names = listed(root);
            const adding = additions(root, name, names);
            if (adding.length === 0) {
                console.log(`"${name}" is already installed.`);
                break;
            }
            apply([...names, ...adding]);
            for (const module of adding.filter((module) => module !== name)) {
                console.log(`Installed "${module}", which "${name}" requires.`);
            }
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
            const needed = dependents(root, name, names);
            if (needed.length) {
                throw new Error(
                    `"${name}" is required by ${needed.map((module) => `"${module}"`).join(', ')}; remove those first.`,
                );
            }
            const data = readable(name) ?? {};
            apply(
                names.filter((module) => module !== name),
                { check: false },
            );
            if (data.tables?.length) {
                console.log(`Its tables stay in the database (migrations only go forward): ${data.tables.join(', ')}.`);
            }
            console.log(
                present(name)
                    ? `Removed "${name}". Its folder stays in modules/${name}; add it back with npm run module:add ${name}.`
                    : `Removed "${name}" from ${LIST}; its folder was already gone.`,
            );
            break;
        }
        case 'preset': {
            if (!name || !PRESETS[name]) {
                if (name) console.error(`There's no preset "${name}".`);
                for (const [preset, { description }] of Object.entries(PRESETS)) {
                    console.log(`${preset}
    ${description}`);
                }
                if (name) process.exit(1);
                break;
            }
            const names = presetModules(name);
            apply(names);
            console.log(`Switched to the "${name}" preset: ${names.length ? names.join(', ') : 'no modules'}.`);
            break;
        }
        case 'set': {
            const wanted = (name ?? '').split(',').filter(Boolean);
            const names = withRequired(wanted);
            apply(names);
            for (const module of names.filter((module) => !wanted.includes(module))) {
                console.log(`Installed "${module}", which another chosen module requires.`);
            }
            console.log(`Modules: ${names.length ? names.join(', ') : 'none'}.`);
            break;
        }
        default:
            console.error(
                'Usage: npm run module:list | module:add <name> | module:remove <name> | module:preset [name] | module:set <a,b,c>',
            );
            process.exit(1);
    }
} catch (error) {
    console.error(error instanceof Error ? error.message : error);
    process.exit(1);
}
