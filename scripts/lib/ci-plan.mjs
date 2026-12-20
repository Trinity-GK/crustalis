// Which CI jobs and tests a change needs (`npm run ci` without arguments). Each changed file maps to
// what it can break: docs to nothing, one test file to that test, a module to its own tests and the
// tests that name it, the kernel to every Rust test. Files the rules don't know run everything.

import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

/**
 * @typedef {{
 *   jobs: Set<'rust' | 'frontend' | 'audit' | 'e2e' | 'ui-kits' | 'restore-drill'>,
 *   rustTests: 'all' | { targets: Set<string>, modules: Set<string>, crates: Set<string> },
 *   reasons: string[],
 * }} Plan
 */

/** @returns {Plan} */
export function planFor(files, root = '.') {
    /** @type {Plan} */
    const plan = {
        jobs: new Set(),
        rustTests: { targets: new Set(), modules: new Set(), crates: new Set() },
        reasons: [],
    };
    const all = (why) => {
        plan.jobs.add('rust').add('frontend').add('audit').add('e2e');
        plan.rustTests = 'all';
        plan.reasons.push(why);
    };
    const allRust = (why) => {
        plan.jobs.add('rust');
        plan.rustTests = 'all';
        plan.reasons.push(why);
    };
    const web = (why) => {
        plan.jobs.add('frontend').add('e2e');
        plan.reasons.push(why);
    };
    const tests = (kind, value, why) => {
        plan.jobs.add('rust');
        if (plan.rustTests !== 'all') plan.rustTests[kind].add(value);
        plan.reasons.push(why);
    };

    for (const file of files) {
        let match;
        // The UI kits the site isn't built with are only checked by their own job.
        if (/^(resources\/js\/site\/ui\/|resources\/js\/vite\/ui-kit|scripts\/lib\/ui\.|cms\.ui\.json$)/.test(file)) {
            plan.jobs.add('ui-kits');
            plan.reasons.push(`${file}: the site's UI kits`);
        }
        // A backup must bring back every table a migration makes, and backups must keep working.
        if (
            /^(modules\/[^/]+\/)?database\/migrations\//.test(file) ||
            /^(src\/support\/backups\.rs|src\/console\/maintenance\.rs|scripts\/restore-drill\.mjs)$/.test(file)
        ) {
            plan.jobs.add('restore-drill');
            plan.reasons.push(`${file}: the backup and restore drill`);
        }
        if (file.endsWith('.md') || /^(docs|\.github|\.githooks)\//.test(file) || file === 'LICENSE') {
            continue;
        } else if (file === 'scripts/restore-drill.mjs') {
            continue;
        } else if (file.startsWith('fuzz/') || file === 'scripts/fuzz.mjs') {
            // Not part of the app or its tests: .github/workflows/fuzz.yml builds and runs them.
            plan.reasons.push(`${file}: the fuzz targets, run by the fuzzing workflow`);
        } else if (/^scripts\/.*\.test\.mjs$/.test(file)) {
            // The scripts' own tests: the quick checks before every push run them.
            plan.reasons.push(`${file}: checked by the quick checks (npm run test:scripts)`);
        } else if (file === 'Cargo.lock' || file === 'deny.toml') {
            plan.jobs.add('audit');
            allRust(`${file}: dependencies changed`);
        } else if (file === 'package.json' || file === 'package-lock.json') {
            plan.jobs.add('audit');
            web(`${file}: npm packages changed`);
        } else if ((match = file.match(/^tests\/([^/]+)\.rs$/))) {
            if (match[1] === 'modules') allRust(`${file}: every module's tests`);
            else tests('targets', match[1], `${file}`);
        } else if (file.startsWith('tests/kernel/')) {
            tests('targets', 'kernel', `${file}: the kernel's tests`);
        } else if (
            /^(src|crates|database|app)\//.test(file) ||
            ['Cargo.toml', 'build.rs'].includes(file) ||
            file.startsWith('tests/')
        ) {
            allRust(`${file}: kernel code, which every test builds on`);
            if (/^(src|app)\//.test(file)) web(`${file}: serves the pages the browser tests open`);
        } else if ((match = file.match(/^modules\/([^/]+)\/(.*)$/))) {
            moduleFile(match[1], match[2], file);
        } else if (/^resources\/lang\/[^/]+\/server\.json$/.test(file)) {
            allRust(`${file}: server messages tests check`);
            plan.jobs.add('frontend');
        } else if (
            /^(resources|public)\//.test(file) ||
            /^(vite\.config|tsconfig|eslint|\.oxlintrc|components)/.test(file)
        ) {
            web(`${file}: frontend`);
        } else if (/^(e2e\/|playwright\.config|scripts\/e2e)/.test(file)) {
            plan.jobs.add('e2e');
            plan.reasons.push(`${file}: browser tests`);
        } else if (['cms.modules.json', 'cms.ui.json', '.env.example', 'modules.registry.json'].includes(file)) {
            all(`${file}: the installed modules or settings`);
        } else {
            all(`${file}: no rule for it, so everything runs`);
        }
    }

    function moduleFile(name, rest, file) {
        if (rest.startsWith('tests/')) {
            tests('modules', name, `${file}`);
        } else if (rest.startsWith('resources/')) {
            web(`${file}: the module's pages`);
        } else if (/^lang\/[^/]+\/(site|admin)\.json$/.test(rest)) {
            plan.jobs.add('frontend');
            plan.reasons.push(`${file}: translations`);
        } else if (rest.endsWith('.md')) {
            // A module's README.
        } else {
            for (const module of [name, ...dependents(name, root)]) {
                tests('modules', module, `${file}: ${module}'s tests`);
                tests('crates', `cms-module-${module}`, `${file}: ${module}'s unit tests`);
                for (const target of testsNaming(module, root)) {
                    tests('targets', target, `${file}: tests/${target}.rs names ${module}`);
                }
            }
            web(`${file}: the module serves pages`);
        }
    }

    plan.reasons = [...new Set(plan.reasons)];
    return plan;
}

/** Installed modules whose Cargo.toml depends on `name`. */
function dependents(name, root) {
    const dir = join(root, 'modules');
    if (!existsSync(dir)) return [];
    return readdirSync(dir).filter((other) => {
        const manifest = join(dir, other, 'Cargo.toml');
        return other !== name && existsSync(manifest) && readFileSync(manifest, 'utf8').includes(`cms-module-${name} `);
    });
}

/**
 * Test targets with a file that mentions the module by name, such as tests of the data export: the
 * kernel's (`tests/kernel/`, one target) and the site's own (`tests/<name>.rs`).
 */
function testsNaming(name, root) {
    const word = new RegExp(`\\b${name}\\b`);
    const mentions = (dir, file) => file.endsWith('.rs') && word.test(readFileSync(join(dir, file), 'utf8'));
    const tests = join(root, 'tests');
    const kernel = join(tests, 'kernel');
    const targets = readdirSync(tests)
        .filter((file) => file !== 'modules.rs' && mentions(tests, file))
        .map((file) => file.replace(/\.rs$/, ''));
    if (existsSync(kernel) && readdirSync(kernel).some((file) => mentions(kernel, file))) targets.push('kernel');
    return targets;
}
