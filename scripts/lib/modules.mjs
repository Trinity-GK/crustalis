// Reads the installed modules for the frontend build and the module scripts: `cms.modules.json`
// lists them, each in `modules/<name>/` with a `module.json` manifest. build.rs does the same checks
// for the Rust build, so a broken or incompatible module fails both.

import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { join, relative, sep } from 'node:path';

/**
 * @typedef {{ name: string, description: string, version: string, cms: string, bundles: string[],
 *   env?: Record<string, { default: string, description: string }>, tables?: string[] }} Manifest
 * @typedef {{ name: string, dir: string, manifest: Manifest }} InstalledModule
 */

export const LIST = 'cms.modules.json';
const NAME = /^[a-z][a-z0-9_]*$/;

/** The CMS version, from Cargo.toml. */
export function cmsVersion(root) {
    const match = readFileSync(join(root, 'Cargo.toml'), 'utf8').match(/^version\s*=\s*"([^"]+)"/m);
    if (!match) throw new Error('Cargo.toml has no package version');
    return match[1];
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

/** Reads and checks a module's manifest. */
export function manifest(root, name) {
    if (!NAME.test(name)) throw new Error(`"${name}" isn't a module name (lowercase letters, digits and _)`);
    const path = join(root, 'modules', name, 'module.json');
    if (!existsSync(path)) throw new Error(`modules/${name}/module.json doesn't exist`);
    /** @type {Manifest} */
    const data = JSON.parse(readFileSync(path, 'utf8'));
    for (const key of ['name', 'description', 'version', 'cms']) {
        if (typeof data[key] !== 'string') throw new Error(`modules/${name}/module.json needs a "${key}" string`);
    }
    if (data.name !== name) throw new Error(`modules/${name}/module.json is named "${data.name}"`);
    return data;
}

/** The installed modules, checked: listed once, present, and made for this CMS version. */
export function installed(root) {
    const version = cmsVersion(root);
    const names = listed(root);
    return names.map((name, index) => {
        if (names.indexOf(name) !== index) throw new Error(`"${name}" is listed twice in ${LIST}`);
        const data = manifest(root, name);
        if (!compatible(data.cms, version)) {
            throw new Error(
                `module "${name}" needs CMS ${data.cms}, but this is ${version}. Update the module or run \`npm run module:remove ${name}\`.`,
            );
        }
        return { name, dir: join(root, 'modules', name), manifest: data };
    });
}

/** Whether `version` meets every comparison in `range`, such as `>=0.1.0, <0.2.0` (as in build.rs). */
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
