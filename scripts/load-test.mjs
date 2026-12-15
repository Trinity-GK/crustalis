// A load test for a running site (`npm run load-test`): many visitors at once for a while, then how
// fast the pages answered and how many failed. Run it against your own staging site, never against
// one you don't run, and before a launch or a campaign rather than during one.
//
//   npm run load-test -- https://staging.example.com
//   npm run load-test -- http://127.0.0.1:8000 --seconds 60 --visitors 50
//   npm run load-test -- <url> --path / --path /blog --path "/search?q=welcome"
//   npm run load-test -- <url> --max-p95 500 --max-errors 1     fail above these (for CI)
//
// Without --path it opens the home page, the sitemap, and up to eight pages the sitemap lists. Every
// visitor asks for the next address as soon as the last one answered, so the result is what the site
// serves flat out from one machine: put it close to the site, and read the numbers as a floor.

import { parseArgs } from 'node:util';

const { values, positionals } = parseArgs({
    allowPositionals: true,
    options: {
        seconds: { type: 'string', default: '30' },
        visitors: { type: 'string', default: '20' },
        path: { type: 'string', multiple: true },
        'max-p95': { type: 'string' },
        'max-errors': { type: 'string' },
        timeout: { type: 'string', default: '10' },
    },
});

const base = new URL(positionals[0] ?? 'http://127.0.0.1:8000');
const seconds = number('seconds');
const visitors = number('visitors');
const timeout = number('timeout') * 1000;
const paths = values.path ?? (await discover());

console.log(`${visitors} visitors for ${seconds}s on ${base.origin}, over ${paths.length} addresses:`);
for (const path of paths) console.log(`  ${path}`);

const results = new Map(paths.map((path) => [path, { times: [], statuses: new Map(), failures: 0 }]));
const started = performance.now();
const deadline = started + seconds * 1000;
let next = 0;

await Promise.all(Array.from({ length: visitors }, visit));
const elapsed = (performance.now() - started) / 1000;

let total = 0;
let failed = 0;
const all = [];
console.log(`\n${'address'.padEnd(40)} ${'requests'.padStart(9)} ${'failed'.padStart(7)}   p50   p95   p99 (ms)`);
for (const [path, result] of results) {
    const count = result.times.length + result.failures;
    const bad =
        result.failures + [...result.statuses].filter(([status]) => status >= 400).reduce((sum, [, n]) => sum + n, 0);
    total += count;
    failed += bad;
    all.push(...result.times);
    console.log(
        `${path.slice(0, 40).padEnd(40)} ${String(count).padStart(9)} ${String(bad).padStart(7)} ${percentiles(result.times)}`,
    );
}
const errorRate = total ? (failed / total) * 100 : 100;
const p95 = percentile(all, 95);
console.log(`${'all'.padEnd(40)} ${String(total).padStart(9)} ${String(failed).padStart(7)} ${percentiles(all)}`);
console.log(`\n${(total / elapsed).toFixed(1)} requests a second, ${errorRate.toFixed(2)}% failed.`);

const statuses = new Map();
for (const result of results.values()) {
    for (const [status, n] of result.statuses) statuses.set(status, (statuses.get(status) ?? 0) + n);
    if (result.failures) statuses.set('no answer', (statuses.get('no answer') ?? 0) + result.failures);
}
console.log(`Answers: ${[...statuses].map(([status, n]) => `${status} × ${n}`).join(', ')}`);
if (statuses.has(429)) {
    console.log('429 means a rate limit answered: those pages limit each address, so spread the test over machines.');
}

const problems = [];
if (values['max-p95'] !== undefined && p95 > number('max-p95')) {
    problems.push(`p95 was ${Math.round(p95)} ms, above ${values['max-p95']} ms`);
}
if (values['max-errors'] !== undefined && errorRate > number('max-errors')) {
    problems.push(`${errorRate.toFixed(2)}% failed, above ${values['max-errors']}%`);
}
if (problems.length) {
    console.error(`\nload test: ${problems.join('; ')}.`);
    process.exitCode = 1;
}

/** One visitor: the addresses in turn, as fast as they answer, until time is up. */
async function visit() {
    while (performance.now() < deadline) {
        const path = paths[next++ % paths.length];
        const result = results.get(path);
        const start = performance.now();
        try {
            const response = await fetch(new URL(path, base), {
                redirect: 'manual',
                signal: AbortSignal.timeout(timeout),
                headers: { 'user-agent': 'crustalis-load-test' },
            });
            await response.arrayBuffer();
            result.times.push(performance.now() - start);
            result.statuses.set(response.status, (result.statuses.get(response.status) ?? 0) + 1);
        } catch {
            result.failures++;
        }
    }
}

/** The home page, the sitemap, and up to eight of the pages it lists on this site. */
async function discover() {
    const found = ['/', '/sitemap.xml'];
    try {
        const response = await fetch(new URL('/sitemap.xml', base), { signal: AbortSignal.timeout(timeout) });
        const xml = response.ok ? await response.text() : '';
        for (const [, location] of xml.matchAll(/<loc>\s*([^<\s]+)\s*<\/loc>/g)) {
            const url = new URL(location);
            const path = url.pathname + url.search;
            // The sitemap names the site's public address, which may not be the one tested here.
            if (!found.includes(path) && !path.endsWith('.xml')) found.push(path);
            if (found.length >= 10) break;
        }
    } catch {
        console.log(`No sitemap at ${base.origin}/sitemap.xml: testing the home page only.`);
    }
    return found;
}

function percentile(times, p) {
    if (times.length === 0) return NaN;
    const sorted = [...times].sort((a, b) => a - b);
    return sorted[Math.min(sorted.length - 1, Math.ceil((p / 100) * sorted.length) - 1)];
}

function percentiles(times) {
    return [50, 95, 99].map((p) => String(Math.round(percentile(times, p))).padStart(5)).join(' ');
}

function number(name) {
    const value = Number(values[name]);
    if (!Number.isFinite(value) || value <= 0) {
        console.error(`load test: --${name} takes a positive number.`);
        process.exit(1);
    }
    return value;
}
