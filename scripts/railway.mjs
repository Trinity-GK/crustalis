// `npm run railway`: puts this repository on Railway, or brings a deploy up to date, in one command.
// It links (or creates) the project, makes the two buckets, keeps the secrets Railway already has
// and generates the missing ones, then applies deploy/railway/railway.ts with them filled in. Run
// it again after changing railway.ts or the options: it changes only what differs.
// See docs/deployment.md#railway.
//
//   npm run railway -- [--name crustalis] [--repository owner/name] [--branch main]
//                      [--preset lean|full] [--region sin|sjc|iad|ams]
//                      [--site-domain example.com] [--admin-domain admin.example.com]
//                      [--media-domain media.example.com] [--reverb-domain ws.example.com]
//                      [--plan] [--yes]
import { execFileSync, spawnSync } from 'node:child_process';
import { randomBytes } from 'node:crypto';
import { existsSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { parseArgs } from 'node:util';

const FILE = 'deploy/railway/railway.ts';
// Next to railway.ts, so it finds media-proxy.ts the same way; ignored by git.
const COPY = 'deploy/railway/.railway.apply.ts';
const MINIMUM_CLI = [5, 42, 1];
const SECRETS = [
    'APP_KEY',
    'BACKUP_ENCRYPTION_KEY',
    'HEALTH_TOKEN',
    'REVERB_APP_ID',
    'REVERB_APP_KEY',
    'REVERB_APP_SECRET',
];

const { values: options } = parseArgs({
    options: {
        name: { type: 'string', default: 'crustalis' },
        repository: { type: 'string' },
        branch: { type: 'string' },
        preset: { type: 'string', default: 'lean' },
        region: { type: 'string', default: 'sin' },
        'site-domain': { type: 'string', default: '' },
        'admin-domain': { type: 'string', default: '' },
        'media-domain': { type: 'string', default: '' },
        'reverb-domain': { type: 'string', default: '' },
        plan: { type: 'boolean', default: false },
        yes: { type: 'boolean', default: false },
    },
});
if (!['lean', 'full'].includes(options.preset)) fail('--preset is `lean` or `full`.');
if (!['sin', 'sjc', 'iad', 'ams'].includes(options.region)) fail('--region is sin, sjc, iad or ams.');

checkCli();
installSdk();
link();

const settings = {
    name: options.name,
    repository: options.repository ?? repository(),
    branch: options.branch ?? git(['branch', '--show-current']),
    preset: options.preset,
    region: options.region,
    domains: {
        site: options['site-domain'],
        admin: options['admin-domain'],
        media: options['media-domain'],
        reverb: options['reverb-domain'],
    },
    buckets: {
        media: ensureBucket(`${options.name}-media`),
        backups: ensureBucket(`${options.name}-backups`),
    },
};
const { secrets, created } = ensureSecrets();

const source = readFileSync(FILE, 'utf8');
const filled = source.replace(
    /\/\/ settings:start\n[\s\S]*?\/\/ settings:end/,
    `const settings: Settings | null = ${JSON.stringify({ ...settings, secrets }, null, 4)};`,
);
if (filled === source) fail(`${FILE} lost its \`// settings:start\` … \`// settings:end\` lines.`);
writeFileSync(COPY, filled);
let applied;
try {
    const command = options.plan ? 'plan' : 'apply';
    applied = railway(['config', command, '--file', COPY, ...(options.yes && !options.plan ? ['--yes'] : [])], {
        inherit: true,
    });
} finally {
    rmSync(COPY, { force: true });
}
if (!applied.ok) fail('Railway didn’t apply the configuration (see above).');
if (options.plan) process.exit(0);

console.log('');
for (const [service, domain] of Object.entries(settings.domains)) {
    if (service === 'reverb' && settings.preset !== 'full') continue;
    if (domain) {
        console.log(`DNS for ${domain} (the ${service} service):`);
        railway(['domain', 'status', domain, '--service', service], { inherit: true });
    } else if (!hasDomain(service)) {
        railway(['domain', '--service', service], { inherit: true });
    }
}
if (created.includes('BACKUP_ENCRYPTION_KEY')) {
    console.log(
        `\nBACKUP_ENCRYPTION_KEY is new: keep a copy away from Railway, or backups can't be restored:\n  ${secrets.BACKUP_ENCRYPTION_KEY}`,
    );
}
console.log(`
Railway builds ${settings.repository}@${settings.branch} from GitHub. If the build says it can't see the
repository, give Railway's GitHub app access to it (https://github.com/apps/railway-app/installations/new),
then redeploy. Set mail and error reporting on the services (MAIL_*, SENTRY_*): later runs leave them alone.
Create the first admin (it asks for the name, email and password): railway ssh --service admin -- app user:create-admin`);

function checkCli() {
    const version = railway(['--version'], { quiet: true });
    if (!version.ok) fail('Install the Railway CLI first: https://docs.railway.com/cli');
    const parts = (version.out.match(/(\d+)\.(\d+)\.(\d+)/) ?? []).slice(1).map(Number);
    const older = MINIMUM_CLI.findIndex((part, index) => parts[index] !== part);
    if (parts.length !== 3 || (older !== -1 && parts[older] < MINIMUM_CLI[older])) {
        fail(
            `Railway CLI ${MINIMUM_CLI.join('.')} or newer is needed (you have ${version.out.trim()}): railway upgrade`,
        );
    }
    if (!railway(['whoami'], { quiet: true }).ok) fail('Sign in to Railway first: railway login');
}

/** The SDK railway.ts imports; not a dependency of the site, so installed without saving. */
function installSdk() {
    if (existsSync(join('node_modules', 'railway', 'package.json'))) return;
    console.log('Installing the Railway SDK (npm install --no-save railway)…');
    const result = spawnSync('npm', ['install', '--no-save', 'railway@^3.22.0'], { stdio: 'inherit', shell: true });
    if (result.status !== 0) fail('Couldn’t install the Railway SDK.');
}

/** This folder's Railway project, made with the given name the first time. */
function link() {
    if (railway(['status', '--json'], { quiet: true }).ok) return;
    console.log(`No Railway project is linked here: creating "${options.name}"…`);
    if (!railway(['init', '--name', options.name], { inherit: true }).ok) fail('Couldn’t create the project.');
}

function repository() {
    const remote = git(['remote', 'get-url', 'origin']);
    const match = remote.match(/github\.com[:/]([^/]+\/[^/]+?)(?:\.git)?$/);
    if (!match) fail(`origin (${remote}) isn't on GitHub: pass --repository owner/name.`);
    return match[1];
}

/** The bucket's S3 credentials, after making it if it doesn't exist yet. */
function ensureBucket(name) {
    const list = json(['bucket', 'list', '--json']) ?? [];
    if (!mentions(list, name) && options.plan) {
        console.log(`Would create the bucket ${name} (${options.region}).`);
        return { endpoint: '', accessKeyId: '', secretAccessKey: '', bucketName: name, region: 'auto' };
    }
    if (!mentions(list, name)) {
        console.log(`Creating the bucket ${name} (${options.region})…`);
        if (!railway(['bucket', 'create', name, '--region', options.region, '--json'], { quiet: true }).ok) {
            fail(`Couldn't create the bucket ${name}.`);
        }
    }
    const credentials = json(['bucket', 'credentials', '--bucket', name, '--json']);
    const fields = ['endpoint', 'accessKeyId', 'secretAccessKey', 'bucketName', 'region'];
    if (!credentials || fields.some((field) => typeof credentials[field] !== 'string')) {
        fail(`Couldn't read the credentials of the bucket ${name}.`);
    }
    return Object.fromEntries(fields.map((field) => [field, credentials[field]]));
}

/** The secrets the admin service already has, plus new ones for any that are missing. */
function ensureSecrets() {
    const existing = json(['variable', 'list', '--service', 'admin', '--json']) ?? {};
    const generate = {
        APP_KEY: () => `base64:${randomBytes(32).toString('base64')}`,
        BACKUP_ENCRYPTION_KEY: () => randomBytes(32).toString('base64'),
        HEALTH_TOKEN: () => randomBytes(24).toString('hex'),
        REVERB_APP_ID: () => String(100000 + (randomBytes(4).readUInt32BE() % 900000)),
        REVERB_APP_KEY: () => randomBytes(16).toString('hex'),
        REVERB_APP_SECRET: () => randomBytes(32).toString('hex'),
    };
    const secrets = {};
    const created = [];
    for (const name of SECRETS) {
        if (typeof existing[name] === 'string' && existing[name] !== '') {
            secrets[name] = existing[name];
        } else {
            secrets[name] = generate[name]();
            created.push(name);
        }
    }
    return { secrets, created };
}

function hasDomain(service) {
    const domains = json(['domain', 'list', '--service', service, '--json']);
    return JSON.stringify(domains ?? []).includes('.');
}

/** Whether `name` appears as a name anywhere in a JSON answer, whatever its shape. */
function mentions(value, name) {
    if (Array.isArray(value)) return value.some((item) => mentions(item, name));
    if (value && typeof value === 'object') {
        return Object.entries(value).some(([key, item]) => (key === 'name' && item === name) || mentions(item, name));
    }
    return false;
}

function json(args) {
    const result = railway(args, { quiet: true });
    if (!result.ok) return null;
    try {
        return JSON.parse(result.out);
    } catch {
        return null;
    }
}

function railway(args, { quiet = false, inherit = false } = {}) {
    const result = spawnSync('railway', args, {
        encoding: 'utf8',
        stdio: inherit ? 'inherit' : ['ignore', 'pipe', quiet ? 'pipe' : 'inherit'],
    });
    return { ok: result.status === 0, out: result.stdout ?? '' };
}

function git(args) {
    return execFileSync('git', args, { encoding: 'utf8' }).trim();
}

function fail(message) {
    console.error(message);
    process.exit(1);
}
