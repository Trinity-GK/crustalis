// Runs `npm audit` and fails on any high or critical advisory that isn't in the ignore list below.
// npm has no ignore list of its own. Each entry says why the advisory doesn't apply; remove it
// once the fix is reachable. CI runs this as `npm run audit` (job "Dependency audit").
import { execSync } from 'node:child_process';

const IGNORED = {
    // zod <4.6.6: memory exhaustion validating oversized collections. Only reached through the
    // shadcn-vue CLI (a dev tool for adding components, pinned by an override in package.json),
    // never in the built site or admin, and it only validates the CLI's own config files.
    'GHSA-mrhx-c7xc-m3w5': 'zod inside the shadcn-vue dev CLI only',
};

let output;
try {
    output = execSync('npm audit --json', { encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 });
} catch (error) {
    // npm audit exits non-zero whenever it finds anything; the JSON is still on stdout.
    output = error.stdout;
}

const report = JSON.parse(output);
if (report.error) {
    console.error(`npm audit failed: ${report.error.summary ?? JSON.stringify(report.error)}`);
    process.exit(1);
}

const advisories = new Map();
for (const vulnerability of Object.values(report.vulnerabilities ?? {})) {
    for (const via of vulnerability.via) {
        if (typeof via === 'object' && ['high', 'critical'].includes(via.severity)) {
            advisories.set(
                via.url.split('/').pop(),
                `${via.severity}: ${via.name} ${via.range} - ${via.title} (${via.url})`,
            );
        }
    }
}

const failing = [...advisories].filter(([id]) => !(id in IGNORED));
for (const [id] of advisories) {
    if (id in IGNORED) console.log(`ignored ${id}: ${IGNORED[id]}`);
}
for (const [, line] of failing) console.error(line);

if (failing.length > 0) {
    console.error(
        `${failing.length} high or critical advisories. Update the package or, if it can't apply, add it to IGNORED with the reason.`,
    );
    process.exit(1);
}
console.log('npm audit: no high or critical advisories outside the ignore list.');
