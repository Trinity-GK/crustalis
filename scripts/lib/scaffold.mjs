// Shared by the `make:*` generators: writing files (or, with `--dry-run`, only saying what would be
// written), running follow-up commands, and the naming helpers they all use. Every generator prints
// one line per file, `created  <path>` or `updated  <path>`, so people and AI agents can see exactly
// what changed.

import { execFileSync, execSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';

export const dryRun = process.argv.includes('--dry-run');

/** The arguments that aren't flags, and the flags as `{ name: value | true }`. */
export function parseArgs(argv = process.argv.slice(2)) {
    const positional = [];
    const flags = {};
    for (let index = 0; index < argv.length; index++) {
        const arg = argv[index];
        if (!arg.startsWith('--')) {
            positional.push(arg);
            continue;
        }
        const [name, value] = arg.slice(2).split(/=(.*)/s);
        flags[name] = value ?? true;
    }
    return { positional, flags };
}

export function fail(message) {
    console.error(message);
    process.exit(1);
}

/** Stops before anything is written when one of `paths` already exists. */
export function refuseExisting(paths) {
    for (const path of paths) {
        if (existsSync(path)) fail(`${path} already exists; nothing was changed.`);
    }
}

export function create(path, contents) {
    if (!dryRun) {
        mkdirSync(dirname(path), { recursive: true });
        writeFileSync(path, contents);
    }
    console.log(`${dryRun ? 'would create' : 'created'}  ${path}`);
}

export function update(path, contents, note = '') {
    if (!dryRun) writeFileSync(path, contents);
    console.log(`${dryRun ? 'would update' : 'updated'}  ${path}${note ? `  (${note})` : ''}`);
}

export function read(path) {
    return readFileSync(path, 'utf8');
}

export function run(command, args) {
    if (dryRun) {
        console.log(`would run  ${command} ${args.join(' ')}`);
        return;
    }
    if (command === process.execPath) {
        execFileSync(command, args, { stdio: 'inherit' });
    } else {
        // Through the shell, which finds npm.cmd and cargo on Windows. The arguments are our own.
        execSync([command, ...args].join(' '), { stdio: 'inherit' });
    }
}

/** Every migration file name, the core's and every module's: names are recorded in one table. */
export function migrationFiles() {
    const modules = existsSync('modules') ? readdirSync('modules').map((m) => `modules/${m}/database/migrations`) : [];
    return ['database/migrations', ...modules].filter((dir) => existsSync(dir)).flatMap((dir) => readdirSync(dir));
}

/**
 * `2026_12_08_142500`: migrations run in name order, so a new one gets the current time, or a
 * second after the newest existing migration when that is later.
 */
export function migrationStamp() {
    const format = (date) =>
        date
            .toISOString()
            .replace(/[-:T]/g, '')
            .slice(0, 14)
            .replace(/^(\d{4})(\d{2})(\d{2})(\d{6})$/, '$1_$2_$3_$4');
    const newest = migrationFiles()
        .map((file) => /^(\d{4})_(\d{2})_(\d{2})_(\d{2})(\d{2})(\d{2})_/.exec(file))
        .filter(Boolean)
        .map(([, y, mo, d, h, mi, se]) => Date.UTC(y, mo - 1, d, h, mi, se))
        .reduce((a, b) => Math.max(a, b), 0);
    return format(new Date(Math.max(Date.now(), newest + 1000)));
}

export const pascal = (text) =>
    text
        .split(/[-_]/)
        .filter(Boolean)
        .map((word) => word[0].toUpperCase() + word.slice(1))
        .join('');

/** `blog_posts` → `Blog posts`. */
export const title = (text) => {
    const words = text.replaceAll(/[-_]/g, ' ');
    return words[0].toUpperCase() + words.slice(1);
};

/** Adds `line` to `path` as a `pub mod` declaration, keeping them sorted like rustfmt does. */
export function addSortedModule(path, line) {
    const lines = read(path).replaceAll('\r\n', '\n').split('\n');
    const declarations = lines.filter((l) => l.startsWith('pub mod '));
    const others = lines.filter((l) => !l.startsWith('pub mod ') && l.trim() !== '');
    const key = (l) => l.slice('pub mod '.length, -1);
    const sorted = [...declarations, line].sort((a, b) => (key(a) < key(b) ? -1 : key(a) > key(b) ? 1 : 0));
    update(path, [...others, ...sorted].join('\n') + '\n');
}
