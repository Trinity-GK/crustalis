// Fails when a string passed to t() in the site or admin frontend has no translation in a language's
// catalog, or when a translation drops or invents a `:placeholder`. English is the key itself, so
// only the other languages are checked. Run with `npm run translations:check`.
//
// Core strings must be in resources/lang/<locale>/. An installed module's strings may be there or in
// its own modules/<name>/lang/<locale>/, which the server merges in (core wording wins).

import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { installed } from './lib/modules.mjs';

const BUNDLES = ['site', 'admin'];
// Matches t('…'), t("…") and t(`…`) without ${}; \1 is the quote, \2 the escaped text.
const call = /\bt\(\s*(['"`])((?:\\.|(?!\1)[^\\])*?)\1/g;

function files(directory) {
    if (!existsSync(directory)) return [];
    return readdirSync(directory).flatMap((name) => {
        const path = join(directory, name);
        if (statSync(path).isDirectory()) return files(path);
        return /\.(vue|ts)$/.test(name) ? [path] : [];
    });
}

function keysIn(directory) {
    const keys = new Set();
    for (const file of files(directory)) {
        for (const [, quote, text] of readFileSync(file, 'utf8').matchAll(call)) {
            if (quote === '`' && text.includes('${')) continue;
            keys.add(text.replace(/\\(.)/g, '$1'));
        }
    }
    return keys;
}

function catalog(path) {
    return existsSync(path) ? JSON.parse(readFileSync(path, 'utf8')) : {};
}

const placeholders = (text) =>
    [...text.matchAll(/:([a-z][a-z0-9_]*)/gi)]
        .map((match) => match[1])
        .sort((a, b) => a.localeCompare(b))
        .join(',');

const locales = readdirSync('resources/lang').filter((locale) => locale !== 'en');
const modules = installed(process.cwd());
let problems = 0;

function check(keys, translations, where) {
    for (const key of keys) {
        if (!(key in translations)) {
            console.error(`${where} is missing: ${JSON.stringify(key)}`);
            problems++;
        } else if (placeholders(key) !== placeholders(translations[key])) {
            console.error(`${where} changes the placeholders of: ${JSON.stringify(key)}`);
            problems++;
        }
    }
}

for (const bundle of BUNDLES) {
    const coreKeys = keysIn(`resources/js/${bundle}`);
    let count = coreKeys.size;

    for (const locale of locales) {
        const core = catalog(`resources/lang/${locale}/${bundle}.json`);
        check(coreKeys, core, `${locale}/${bundle}.json`);

        for (const module of modules) {
            const keys = keysIn(join(module.dir, 'resources', 'js', bundle));
            if (locale === locales[0]) count += keys.size;
            const own = catalog(join(module.dir, 'lang', locale, `${bundle}.json`));
            check(keys, { ...own, ...core }, `modules/${module.name}/lang/${locale}/${bundle}.json`);
        }
    }

    console.log(`${bundle}: ${count} strings checked against ${locales.join(', ')}`);
}

if (problems > 0) {
    console.error(`${problems} translation problem(s).`);
    process.exit(1);
}
