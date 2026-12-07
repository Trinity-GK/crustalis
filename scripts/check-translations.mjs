// Fails when a string passed to t() in the site or admin frontend has no translation in a language's
// catalog, or when a translation drops or invents a `:placeholder`. English is the key itself, so
// only the other languages are checked. Run with `npm run translations:check`.

import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';

const bundles = { site: 'resources/js/site', admin: 'resources/js/admin' };
// Matches t('…'), t("…") and t(`…`) without ${}; \1 is the quote, \2 the escaped text.
const call = /\bt\(\s*(['"`])((?:\\.|(?!\1)[^\\])*?)\1/g;

function files(directory) {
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

const placeholders = (text) =>
    [...text.matchAll(/:([a-z][a-z0-9_]*)/gi)]
        .map((match) => match[1])
        .sort((a, b) => a.localeCompare(b))
        .join(',');

const locales = readdirSync('resources/lang').filter((locale) => locale !== 'en');
let problems = 0;

for (const [bundle, directory] of Object.entries(bundles)) {
    const keys = keysIn(directory);

    for (const locale of locales) {
        const catalog = JSON.parse(readFileSync(`resources/lang/${locale}/${bundle}.json`, 'utf8'));

        for (const key of keys) {
            if (!(key in catalog)) {
                console.error(`${locale}/${bundle}.json is missing: ${JSON.stringify(key)}`);
                problems++;
            } else if (placeholders(key) !== placeholders(catalog[key])) {
                console.error(`${locale}/${bundle}.json changes the placeholders of: ${JSON.stringify(key)}`);
                problems++;
            }
        }
    }

    console.log(`${bundle}: ${keys.size} strings checked against ${locales.join(', ')}`);
}

if (problems > 0) {
    console.error(`${problems} translation problem(s).`);
    process.exit(1);
}
