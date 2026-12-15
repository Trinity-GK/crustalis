// Brings a site up to a newer CMS release: `npm run cms:update`. It fetches the `upstream` remote
// (the CMS the site was made from), shows the CHANGELOG since the site's version with its upgrade
// notes and what the release changes for this site (its modules, and the files you changed yourself
// that it changes too: scripts/lib/overlap.mjs), and after you confirm merges the release, installs
// packages, keeps each module's requirements installed and runs the migrations.
//
//   npm run cms:update                   the newest stable release
//   npm run cms:update -- --pre          the newest release, release candidates included
//   npm run cms:update -- --to v1.2.0    a given release (or `--to main` for unreleased work)
//   npm run cms:update -- --yes          without asking
//   npm run cms:update -- --finish       after fixing a merge that stopped on conflicts
//
// Features that left the kernel for a module since the site's version are kept: the module step
// adds their modules to cms.modules.json (scripts/lib/upgrades.mjs).
//
// Back up the database first: migrations only move forward (docs/upgrading.md).

import { execFileSync, spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import * as p from '@clack/prompts';
import { describe, overlap } from './lib/overlap.mjs';
import { compareVersions, newestRelease } from './lib/versions.mjs';

const args = process.argv.slice(2);
const option = (name) => {
    const at = args.indexOf(`--${name}`);
    return at === -1 ? undefined : args[at + 1];
};

p.intro(' Update the CMS ');

if (args.includes('--finish')) finish('the merge');

if (git('status', '--porcelain').trim() !== '') {
    stop('Commit or set aside your changes first, so the update is a merge of its own.');
}
if (!git('remote').split('\n').includes('upstream')) {
    stop(
        'There is no `upstream` remote. Add the CMS as one:\n' +
            'git remote add upstream https://github.com/Trinity-GK/crustalis.git\n' +
            'git remote set-url --push upstream DISABLED',
    );
}

const spin = p.spinner();
spin.start('Fetching the CMS');
git('fetch', '--quiet', '--tags', 'upstream');
spin.stop('Fetched the CMS');

const newest = newestRelease(git('tag', '--list', 'v*').split('\n').filter(Boolean), { pre: args.includes('--pre') });
const target = option('to') === 'main' ? 'upstream/main' : (option('to') ?? newest ?? 'upstream/main');
if (spawnSync('git', ['rev-parse', '--verify', '--quiet', `${target}^{commit}`]).status !== 0) {
    stop(`There's no release or branch "${target}".`);
}
if (spawnSync('git', ['merge-base', '--is-ancestor', target, 'HEAD']).status === 0) {
    p.outro(`Already up to date with ${target}.`);
    process.exit(0);
}

const current = version(readFileSync('Cargo.toml', 'utf8'));
const notes = newer(git('show', `${target}:CHANGELOG.md`), current);
p.note(notes || 'No CHANGELOG entries since your version.', `What's new since ${current}`);
p.note(describe(siteChanges(target)), 'What it changes for this site');

if (!args.includes('--yes')) {
    const go = await p.confirm({ message: `Merge ${target}? Back up the database first.` });
    if (p.isCancel(go) || !go) {
        p.cancel('Nothing changed.');
        process.exit(0);
    }
}

if (spawnSync('git', ['merge', '--no-edit', target], { stdio: 'inherit' }).status !== 0) {
    stop(
        'The merge stopped on conflicts. Fix them, `git commit`, then run `npm run cms:update -- --finish`. ' +
            '`git merge --abort` puts everything back.',
    );
}

finish(target);

/** Packages, the module list (requirements, and features that left the kernel) and migrations. */
function finish(to) {
    run('npm', ['install', '--no-audit', '--no-fund']);
    // Setting the same list installs what a module has come to require, and what left the kernel.
    const { modules } = JSON.parse(readFileSync('cms.modules.json', 'utf8'));
    run(process.execPath, ['scripts/modules.mjs', 'set', modules.join(',')]);
    run('cargo', ['run', '--quiet', '--', 'migrate']);

    p.outro(
        `Updated to ${to}. Check the upgrade notes above, run \`npm run ci\`, and commit any files the module step changed.`,
    );
    process.exit(0);
}

/** The site's modules the update changes, and the files both the site and the update changed. */
function siteChanges(to) {
    const base = git('merge-base', 'HEAD', to).trim();
    const files = (...range) =>
        git('diff', '--name-only', '--no-renames', ...range)
            .split('\n')
            .filter(Boolean);
    // `merge-tree --write-tree` (git 2.38) tries the merge without touching the working tree: it
    // exits with 1 and names the conflicted files when there are some.
    const trial = spawnSync('git', ['merge-tree', '--write-tree', '--name-only', '--no-messages', 'HEAD', to], {
        encoding: 'utf8',
    });
    const conflicts =
        trial.status === 0 ? [] : trial.status === 1 ? trial.stdout.split('\n').slice(1).filter(Boolean) : null;

    return overlap({
        ours: files(base, 'HEAD'),
        theirs: files(base, to),
        conflicts,
        modules: JSON.parse(readFileSync('cms.modules.json', 'utf8')).modules,
    });
}

function version(cargoToml) {
    return /^\[workspace\.package\][^[]*?^version\s*=\s*"([^"]+)"/m.exec(cargoToml)?.[1] ?? '0.0.0';
}

/** The CHANGELOG's sections for versions after `current`, and its Unreleased section. */
function newer(changelog, current) {
    const sections = changelog.split(/^(?=## \[)/m).slice(1);
    return sections
        .filter((section) => {
            const name = /^## \[([^\]]+)\]/.exec(section)[1];
            return name === 'Unreleased' ? target === 'upstream/main' : later(name, current);
        })
        .map((section) => section.replace(/^\[[^\]]+\]: .*$/gm, '').trim())
        .filter((section) => !/^## \[Unreleased\]$/.test(section))
        .join('\n\n');
}

function later(a, b) {
    return compareVersions(a, b) > 0;
}

function git(...gitArgs) {
    return execFileSync('git', gitArgs, { encoding: 'utf8' });
}

function run(command, commandArgs) {
    p.log.step([command, ...commandArgs].join(' '));
    // npm is a .cmd script on Windows, which needs a shell; node's own path may hold spaces, so not that.
    const shell = process.platform === 'win32' && command !== process.execPath;
    const result = spawnSync(command, commandArgs, { stdio: 'inherit', shell });
    if (result.status !== 0) stop(`${command} ${commandArgs.join(' ')} failed.`);
}

function stop(message) {
    p.cancel(message);
    process.exit(1);
}
