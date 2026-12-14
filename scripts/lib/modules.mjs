// Reads the installed modules for the frontend build and the module scripts: `cms.modules.json`
// lists them, each in `modules/<name>/` with a `module.json` manifest. build.rs does the same checks
// for the Rust build, so a broken or incompatible module fails both.

import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { join, relative, sep } from 'node:path';

/**
 * @typedef {{ name: string, description: string, version: string, cms: string, bundles: string[],
 *   env?: Record<string, { default: string, description: string }>, tables?: string[],
 *   requires?: string[], conflicts?: string[], guide?: { title: string, path: string } }} Manifest
 * @typedef {{ name: string, dir: string, manifest: Manifest }} InstalledModule
 */

export const LIST = 'cms.modules.json';
const NAME = /^[a-z][a-z0-9_]*$/;
/** Rust keywords: the site re-exports each module under its name (`app::modules::<name>`). */
const KEYWORDS = new Set(
    'abstract as async await become box break const continue crate do dyn else enum extern false final fn for gen if impl in let loop macro match mod move mut override priv pub ref return self static struct super trait true try type typeof union unsafe unsized use virtual where while yield'.split(
        ' ',
    ),
);

/** The CMS version, from Cargo.toml. */
export function cmsVersion(root) {
    const match = readFileSync(join(root, 'Cargo.toml'), 'utf8').match(/^version\s*=\s*"([^"]+)"/m);
    if (!match) throw new Error('Cargo.toml has no package version');
    return match[1];
}

/** The CMS version that last wrote cms.modules.json, or `undefined` for a list from before 2.0. */
export function listedFor(root) {
    return JSON.parse(readFileSync(join(root, LIST), 'utf8')).cms_version;
}

/** The names in cms.modules.json, in order. */
export function listed(root) {
    const json = JSON.parse(readFileSync(join(root, LIST), 'utf8'));
    if (!Array.isArray(json.modules)) throw new Error(`${LIST} needs a "modules" list`);
    return json.modules;
}

/** Every module folder in modules/, installed or not. */
export function available(root) {
    const dir = join(root, 'modules');
    if (!existsSync(dir)) return [];
    return readdirSync(dir)
        .filter((name) => existsSync(join(dir, name, 'module.json')))
        .sort();
}

/** Why `name` can't name a module, or `null` when it can. */
export function nameProblem(name) {
    if (!NAME.test(name)) return `"${name}" isn't a module name (lowercase letters, digits and _)`;
    if (KEYWORDS.has(name)) return `"${name}" is a Rust keyword, so it can't be a module name`;
    return null;
}

/** Reads and checks a module's manifest. */
export function manifest(root, name) {
    const problem = nameProblem(name);
    if (problem) throw new Error(problem);
    const path = join(root, 'modules', name, 'module.json');
    if (!existsSync(path)) throw new Error(`modules/${name}/module.json doesn't exist`);
    /** @type {Manifest} */
    const data = JSON.parse(readFileSync(path, 'utf8'));
    for (const key of ['name', 'description', 'version', 'cms']) {
        if (typeof data[key] !== 'string') throw new Error(`modules/${name}/module.json needs a "${key}" string`);
    }
    if (data.name !== name) throw new Error(`modules/${name}/module.json is named "${data.name}"`);
    for (const key of ['requires', 'conflicts']) {
        const list = data[key] ?? [];
        if (!Array.isArray(list) || list.some((other) => typeof other !== 'string' || !NAME.test(other))) {
            throw new Error(`modules/${name}/module.json "${key}" must be a list of module names`);
        }
    }
    return data;
}

/** The installed modules, checked: listed once, present, and made for this CMS version. */
export function installed(root, names = listed(root)) {
    const version = cmsVersion(root);
    return names.map((name, index) => {
        if (names.indexOf(name) !== index) throw new Error(`"${name}" is listed twice in ${LIST}`);
        const data = manifest(root, name);
        if (!compatible(data.cms, version)) {
            throw new Error(
                `module "${name}" needs CMS ${data.cms}, but this is ${version}. Update the module or run \`npm run module:remove ${name}\`.`,
            );
        }
        for (const required of data.requires ?? []) {
            if (!names.includes(required)) {
                throw new Error(
                    `module "${name}" requires "${required}", which isn't installed. Run \`npm run module:add ${required}\`.`,
                );
            }
        }
        for (const conflict of data.conflicts ?? []) {
            if (names.includes(conflict)) {
                throw new Error(`modules "${name}" and "${conflict}" can't be installed together.`);
            }
        }
        return { name, dir: join(root, 'modules', name), manifest: data };
    });
}

/**
 * What installing `name` next to `names` adds, in order: the modules it requires that aren't
 * installed yet (theirs first), then itself. Throws on a cycle, a missing module or a conflict.
 */
export function additions(root, name, names) {
    const order = [];
    const visit = (module, path) => {
        if (names.includes(module) || order.includes(module)) return;
        if (path.includes(module))
            throw new Error(`modules require each other in a loop: ${[...path, module].join(' → ')}`);
        const data = manifest(root, module);
        for (const required of data.requires ?? []) visit(required, [...path, module]);
        order.push(module);
    };
    visit(name, []);

    const after = [...names, ...order];
    for (const module of after) {
        for (const conflict of manifest(root, module).conflicts ?? []) {
            if (after.includes(conflict)) {
                throw new Error(`"${module}" can't be installed next to "${conflict}"; remove one of them first.`);
            }
        }
    }
    return order;
}

/** The installed modules that require `name` (skipping any whose manifest is gone or unreadable). */
export function dependents(root, name, names) {
    const requires = (module) => {
        try {
            return manifest(root, module).requires ?? [];
        } catch {
            return [];
        }
    };
    return names.filter((module) => module !== name && requires(module).includes(name));
}

/** Whether `version` meets every comparison in `range`, such as `>=1.0.0, <2.0.0` (as in build.rs). */
export function compatible(range, version) {
    const have = parse(version);
    if (!have) return false;
    return range
        .split(',')
        .map((part) => part.trim())
        .every((comparison) => {
            const [, operator = '=', wanted] = comparison.match(/^(>=|<=|>|<|=)?\s*(.+)$/) ?? [];
            const want = parse(wanted ?? '');
            if (!want) return false;
            const order = compare(have, want);
            return { '>=': order >= 0, '<=': order <= 0, '>': order > 0, '<': order < 0, '=': order === 0 }[operator];
        });
}

function parse(version) {
    const parts = version.split(/[-+]/)[0].split('.');
    if (parts.length > 3 || parts.some((part) => !/^\d+$/.test(part))) return undefined;
    return [0, 1, 2].map((index) => Number(parts[index] ?? 0));
}

function compare(a, b) {
    for (let index = 0; index < 3; index++) {
        if (a[index] !== b[index]) return a[index] - b[index];
    }
    return 0;
}

/** A module's pages for `bundle` (site or admin): component name → file, relative to the root. */
export function pages(root, module, bundle) {
    const dir = join(module.dir, 'resources', 'js', bundle, 'pages');
    return Object.fromEntries(
        files(dir)
            .filter((file) => file.endsWith('.vue'))
            .map((file) => [
                relative(dir, file)
                    .split(sep)
                    .join('/')
                    .replace(/\.vue$/, ''),
                relative(root, file).split(sep).join('/'),
            ]),
    );
}

export function files(dir) {
    if (!existsSync(dir)) return [];
    return readdirSync(dir).flatMap((entry) => {
        const path = join(dir, entry);
        return statSync(path).isDirectory() ? files(path) : [path];
    });
}
