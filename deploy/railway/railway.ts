// Railway (Infrastructure as Code): the whole CMS from this repository. Don't apply this file
// yourself: `npm run railway` (scripts/railway.mjs) fills in `settings` below in a copy, applies
// that copy and deletes it, so the secrets and bucket keys never land in the repository.
// See docs/deployment.md#railway.
//
// The lean preset (the default) is what a small site needs: site, admin, the SSR renderer, the
// scheduler, Postgres, two buckets and a proxy that serves the media bucket. Jobs run inside the
// request that queues them and there are no live updates. `--preset full` adds Redis, a queue worker
// and the WebSocket server (Reverb) for live updates.
import { bucket, defineRailway, fn, github, postgres, project, redis, service, type VariableValue } from 'railway/iac';

type Env = Record<string, string | VariableValue>;

type Bucket = { endpoint: string; accessKeyId: string; secretAccessKey: string; bucketName: string; region: string };
type Settings = {
    name: string;
    repository: string;
    branch: string;
    preset: 'lean' | 'full';
    region: 'sjc' | 'iad' | 'ams' | 'sin';
    /** Custom domains, or '' for the service's own `*.up.railway.app` address. */
    domains: { site: string; admin: string; media: string; reverb: string };
    secrets: {
        APP_KEY: string;
        BACKUP_ENCRYPTION_KEY: string;
        HEALTH_TOKEN: string;
        REVERB_APP_ID: string;
        REVERB_APP_KEY: string;
        REVERB_APP_SECRET: string;
    };
    buckets: { media: Bucket; backups: Bucket };
};

// settings:start
const settings = null as Settings | null;
// settings:end

/** A service's public address: its custom domain, or the one Railway gave it. */
function url(service: string, domain: string): string {
    return domain ? `https://${domain}` : `https://\${{${service}.RAILWAY_PUBLIC_DOMAIN}}`;
}

export default defineRailway(() => {
    if (!settings) {
        throw new Error('Run `npm run railway`, which fills in this file’s settings (docs/deployment.md#railway).');
    }
    const { domains, secrets, buckets } = settings;
    const full = settings.preset === 'full';
    const source = github(settings.repository, { branch: settings.branch });
    const app = { dockerfilePath: 'docker/railway/app.Dockerfile' };

    const db = postgres('postgres');
    const cache = full ? redis('redis') : null;
    // Named after the project: a bucket and the `media` service can't share a name.
    const mediaBucket = bucket(`${settings.name}-media`, { region: settings.region });
    const backupBucket = bucket(`${settings.name}-backups`, { region: settings.region });

    const shared: Env = {
        APP_ENV: 'production',
        APP_DEBUG: 'false',
        APP_KEY: secrets.APP_KEY,
        SITE_URL: url('site', domains.site),
        ADMIN_URL: url('admin', domains.admin),
        DB_CONNECTION: 'postgres',
        DATABASE_URL: db.env.DATABASE_URL,
        ...(cache
            ? {
                  REDIS_URL: cache.env.REDIS_URL,
                  SESSION_DRIVER: 'redis',
                  CACHE_STORE: 'redis',
                  QUEUE_CONNECTION: 'redis',
              }
            : { SESSION_DRIVER: 'database', CACHE_STORE: 'database', QUEUE_CONNECTION: 'sync' }),
        SESSION_ENCRYPT: 'true',
        // Railway buckets are private and path-style: uploads go to the bucket, and the `media`
        // proxy below serves them at MEDIA_URL.
        MEDIA_DISK: 's3',
        MEDIA_URL: url('media', domains.media),
        AWS_ACCESS_KEY_ID: buckets.media.accessKeyId,
        AWS_SECRET_ACCESS_KEY: buckets.media.secretAccessKey,
        AWS_DEFAULT_REGION: buckets.media.region,
        AWS_BUCKET: buckets.media.bucketName,
        AWS_ENDPOINT: buckets.media.endpoint,
        AWS_USE_PATH_STYLE_ENDPOINT: 'true',
        BACKUP_DISK: 'backups',
        BACKUP_S3_BUCKET: buckets.backups.bucketName,
        BACKUP_S3_REGION: buckets.backups.region,
        BACKUP_S3_ENDPOINT: buckets.backups.endpoint,
        BACKUP_S3_KEY: buckets.backups.accessKeyId,
        BACKUP_S3_SECRET: buckets.backups.secretAccessKey,
        BACKUP_S3_PATH_STYLE: 'true',
        BACKUP_ENCRYPTION_KEY: secrets.BACKUP_ENCRYPTION_KEY,
        HEALTH_TOKEN: secrets.HEALTH_TOKEN,
        BROADCAST_CONNECTION: full ? 'reverb' : 'log',
        // Railway's edge proxy forwards from its private network.
        TRUSTED_PROXIES: '100.64.0.0/10',
        // The port a domain sends traffic to; the app listens on PORT.
        PORT: '8080',
    };

    const reverb = full
        ? service('reverb', {
              source,
              build: app,
              start: 'app reverb:start',
              domains: domains.reverb ? [domains.reverb] : undefined,
              env: {
                  ...shared,
                  APP_ROLE: 'admin',
                  REVERB_APP_ID: secrets.REVERB_APP_ID,
                  REVERB_APP_KEY: secrets.REVERB_APP_KEY,
                  REVERB_APP_SECRET: secrets.REVERB_APP_SECRET,
                  REVERB_SERVER_HOST: '0.0.0.0',
                  REVERB_SERVER_PORT: '8080',
                  PORT: '8080',
              },
          })
        : null;
    const live: Env = reverb
        ? {
              REVERB_APP_ID: secrets.REVERB_APP_ID,
              REVERB_APP_KEY: secrets.REVERB_APP_KEY,
              REVERB_APP_SECRET: secrets.REVERB_APP_SECRET,
              REVERB_HOST: reverb.env.RAILWAY_PRIVATE_DOMAIN,
              REVERB_PORT: '8080',
              REVERB_SCHEME: 'http',
              REVERB_PUBLIC_URL: url('reverb', domains.reverb),
          }
        : {};

    const ssr = service('ssr', {
        source,
        build: { dockerfilePath: 'docker/railway/ssr.Dockerfile' },
        env: { PORT: '13714' },
    });

    const admin = service('admin', {
        source,
        build: app,
        preDeploy: 'app migrate --force',
        healthcheck: '/up',
        domains: domains.admin ? [domains.admin] : undefined,
        env: { ...shared, ...live, APP_ROLE: 'admin', SESSION_COOKIE: 'cms_admin_session' },
    });

    const site = service('site', {
        source,
        build: app,
        healthcheck: '/up',
        domains: domains.site ? [domains.site] : undefined,
        env: {
            ...shared,
            ...live,
            APP_ROLE: 'site',
            SESSION_COOKIE: 'cms_site_session',
            INERTIA_SSR: 'true',
            SSR_URL: 'http://${{ssr.RAILWAY_PRIVATE_DOMAIN}}:13714',
        },
    });

    // Pruning, scheduled pages and backups at the SCHEDULE_* times; each task takes a lock.
    const scheduler = service('scheduler', {
        source,
        build: app,
        start: 'app schedule:work',
        env: { ...shared, ...live, APP_ROLE: 'admin' },
    });

    const worker = full
        ? service('worker', {
              source,
              build: app,
              start: 'app queue:work',
              env: { ...shared, ...live, APP_ROLE: 'admin' },
          })
        : null;

    const media = fn('media', {
        codeFile: './media-proxy.ts',
        domains: domains.media ? [domains.media] : undefined,
        env: {
            BUCKET_ACCESS_KEY_ID: buckets.media.accessKeyId,
            BUCKET_SECRET_ACCESS_KEY: buckets.media.secretAccessKey,
            BUCKET_NAME: buckets.media.bucketName,
            BUCKET_ENDPOINT: buckets.media.endpoint,
            BUCKET_REGION: buckets.media.region,
            PORT: '8080',
        },
    });

    return project(settings.name, {
        resources: [db, mediaBucket, backupBucket, site, admin, ssr, scheduler, media, cache, worker, reverb].filter(
            (resource) => resource !== null,
        ),
        // Mail, error reporting and the like are yours to set on the services in the dashboard: a
        // later `npm run railway` leaves these alone.
        variables: { ignore: ['MAIL_*', 'SENTRY_*', 'HEARTBEAT_URL', 'TURNSTILE_*', 'APP_NAME', 'APP_LOCALES'] },
    });
});
