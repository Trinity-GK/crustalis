// Modules from other repositories. `npm run module:add github:acme/cms-gallery#v1.2.0` clones the
// repository (a module's folder at its root: module.json, Cargo.toml, src/...) into
// modules/<name>/, where it builds like a first-party module and is committed with the site. The
// folder's .source.json remembers where it came from, for `npm run module:update`.
// modules.registry.json lists modules from other repositories that `npm run module:search` finds.

import { execFileSync } from 'node:child_process';
import { cpSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { nameProblem } from './modules.mjs';

export const SOURCE = '.source.json';
export const REGISTRY = 'modules.registry.json';

/** Whether `value` names a repository rather than a module. */
export function isSource(value) {
    return /^(github:|[a-z]+:\/\/|git@)/.test(value);
}

/** The clone URL and the branch or tag of `github:owner/repo#ref`, or of a git URL with `#ref`. */
export function parseSource(source) {
    const [location, ref] = source.split('#');
    const github = /^github:([\w.-]+)\/([\w.-]+?)(?:\.git)?$/.exec(location);
    if (github) return { url: `https://github.com/${github[1]}/${github[2]}.git`, ref };
    if (/^([a-z]+:\/\/|git@)\S+$/.test(location)) return { url: location, ref };
    throw new Error(
        `"${source}" isn't a repository: use github:owner/repo, a git URL, and #branch-or-tag if you like.`,
    );
}

/** The source and commit a fetched module came from, or `null` for one that's part of this CMS. */
export function sourceOf(root, name) {
    const path = join(root, 'modules', name, SOURCE);
    return existsSync(path) ? JSON.parse(readFileSync(path, 'utf8')) : null;
}

/**
 * Clones `source` into modules/<its name>/ and returns the name and commit. With `replace`, an
 * existing folder of that name is swapped for the new one (after the new one is checked). With
 * `commit`, the clone must be that commit (a registry entry's pin: a tag moved since it was listed
 * is refused). With `name`, the module must have that name, so an update can't overwrite another.
 */
export function fetchModule(root, source, { replace = false, commit: pinned, name: expected } = {}) {
    const { url, ref } = parseSource(source);
    const temp = mkdtempSync(join(tmpdir(), 'cms-module-'));
    try {
        // Byte for byte, whatever the machine's core.autocrlf says: the formatter wants the LF endings
        // modules are written with.
        git([
            '-c',
            'core.autocrlf=false',
            'clone',
            '--quiet',
            '--depth',
            '1',
            ...(ref ? ['--branch', ref] : []),
            url,
            temp,
        ]);
        const commit = git(['-C', temp, 'rev-parse', 'HEAD']).trim();
        if (pinned && commit !== pinned) {
            throw new Error(
                `${source} is now commit ${commit.slice(0, 12)}, not the ${pinned.slice(0, 12)} the registry lists. ` +
                    'Someone moved the tag: check the change before you trust it.',
            );
        }
        if (!existsSync(join(temp, 'module.json'))) {
            throw new Error(`${source} has no module.json at its root, so it isn't a CMS module.`);
        }
        const { name } = JSON.parse(readFileSync(join(temp, 'module.json'), 'utf8'));
        const problem = typeof name === 'string' ? nameProblem(name) : 'its module.json has no "name"';
        if (problem) throw new Error(`${source}: ${problem}.`);
        if (expected && name !== expected) {
            throw new Error(`${source} is the module "${name}", not "${expected}".`);
        }

        const dir = join(root, 'modules', name);
        if (existsSync(dir)) {
            if (!replace) {
                throw new Error(
                    `modules/${name} already exists. To update a fetched module: npm run module:update ${name}`,
                );
            }
            rmSync(dir, { recursive: true, force: true });
        }
        rmSync(join(temp, '.git'), { recursive: true, force: true });
        cpSync(temp, dir, { recursive: true });
        writeFileSync(join(dir, SOURCE), `${JSON.stringify({ source, commit }, null, 4)}\n`);
        return { name, commit };
    } finally {
        rmSync(temp, { recursive: true, force: true });
    }
}

/**
 * The registry's modules, checked: `{ name, description, source, commit }`, each name once. The
 * commit pins what the source's tag pointed at when it was listed.
 */
export function registry(root) {
    const path = join(root, REGISTRY);
    if (!existsSync(path)) return [];
    const { modules } = JSON.parse(readFileSync(path, 'utf8'));
    if (!Array.isArray(modules)) throw new Error(`${REGISTRY} needs a "modules" list`);
    const seen = new Set();
    for (const entry of modules) {
        for (const key of ['name', 'description', 'source', 'commit']) {
            if (typeof entry?.[key] !== 'string' || entry[key] === '') {
                throw new Error(`${REGISTRY}: every module needs a "${key}" (${JSON.stringify(entry)})`);
            }
        }
        const problem = nameProblem(entry.name);
        if (problem) throw new Error(`${REGISTRY}: ${problem}`);
        if (!/^[0-9a-f]{40}$/.test(entry.commit)) {
            throw new Error(`${REGISTRY}: "${entry.name}" needs its full 40-character "commit"`);
        }
        if (seen.has(entry.name)) throw new Error(`${REGISTRY} lists "${entry.name}" twice`);
        seen.add(entry.name);
        parseSource(entry.source);
    }
    return modules;
}

function git(args) {
    try {
        return execFileSync('git', args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] });
    } catch (error) {
        throw new Error(`git ${args[0]} failed: ${String(error.stderr ?? error.message).trim()}`);
    }
}
