// Railway (Infrastructure as Code): Postgres, Redis, the site, the admin panel, SSR, the queue
// worker, the scheduler and the WebSocket server, all from this repository. See
// docs/deployment.md#railway.
//
//   npm install --no-save railway
//   railway login && railway link
//   railway config plan --file deploy/railway/railway.ts
//   railway config apply --file deploy/railway/railway.ts
//
// Set the shared variables first (Project → Settings → Shared Variables): APP_KEY, SITE_URL,
// ADMIN_URL, REVERB_PUBLIC_URL, REVERB_APP_ID, REVERB_APP_KEY, REVERB_APP_SECRET, MAIL_MAILER,
// MAIL_FROM_ADDRESS and the AWS_* / BACKUP_BUCKET settings of your media and backup buckets.
import { defineRailway, github, postgres, project, redis, service } from 'railway/iac';

const REPOSITORY = 'your-name/your-cms';

export default defineRailway((ctx) => {
    const db = postgres('postgres');
    const cache = redis('redis');
    const source = github(REPOSITORY, { branch: 'main' });

    const shared = {
        APP_KEY: ctx.shared.APP_KEY,
        SITE_URL: ctx.shared.SITE_URL,
        ADMIN_URL: ctx.shared.ADMIN_URL,
        MAIL_MAILER: ctx.shared.MAIL_MAILER,
        MAIL_FROM_ADDRESS: ctx.shared.MAIL_FROM_ADDRESS,
        DB_CONNECTION: 'postgres',
        DATABASE_URL: db.env.DATABASE_URL,
        REDIS_URL: cache.env.REDIS_URL,
        SESSION_DRIVER: 'redis',
        SESSION_ENCRYPT: 'true',
        CACHE_STORE: 'redis',
        QUEUE_CONNECTION: 'redis',
        // Several services share uploads and backups, so they live in buckets, not volumes.
        MEDIA_DISK: 's3',
        BACKUP_DISK: 'backups',
        AWS_ACCESS_KEY_ID: ctx.shared.AWS_ACCESS_KEY_ID,
        AWS_SECRET_ACCESS_KEY: ctx.shared.AWS_SECRET_ACCESS_KEY,
        AWS_DEFAULT_REGION: ctx.shared.AWS_DEFAULT_REGION,
        AWS_BUCKET: ctx.shared.AWS_BUCKET,
        AWS_ENDPOINT: ctx.shared.AWS_ENDPOINT,
        BACKUP_BUCKET: ctx.shared.BACKUP_BUCKET,
        BROADCAST_CONNECTION: 'reverb',
        REVERB_APP_ID: ctx.shared.REVERB_APP_ID,
        REVERB_APP_KEY: ctx.shared.REVERB_APP_KEY,
        REVERB_APP_SECRET: ctx.shared.REVERB_APP_SECRET,
        REVERB_PUBLIC_URL: ctx.shared.REVERB_PUBLIC_URL,
        // Railway's edge proxy forwards from its private network.
        TRUSTED_PROXIES: '100.64.0.0/10',
    };

    // Keeps connections in memory: one replica.
    const reverb = service('reverb', {
        source,
        start: 'app reverb:start',
        env: {
            ...shared,
            APP_ROLE: 'admin',
            REVERB_SERVER_HOST: '0.0.0.0',
            REVERB_SERVER_PORT: '8080',
            PORT: '8080',
        },
    });

    const live = {
        REVERB_HOST: reverb.env.RAILWAY_PRIVATE_DOMAIN,
        REVERB_PORT: '8080',
        REVERB_SCHEME: 'http',
    };

    const ssr = service('ssr', {
        source,
        env: { RAILWAY_DOCKERFILE_PATH: 'docker/ssr.Dockerfile' },
    });

    const admin = service('admin', {
        source,
        preDeploy: 'app migrate --force',
        healthcheck: '/up',
        env: { ...shared, ...live, APP_ROLE: 'admin', SESSION_COOKIE: 'cms_admin_session' },
    });

    const site = service('site', {
        source,
        healthcheck: '/up',
        env: {
            ...shared,
            ...live,
            APP_ROLE: 'site',
            SESSION_COOKIE: 'cms_site_session',
            INERTIA_SSR: 'true',
            SSR_URL: 'http://ssr.railway.internal:13714',
        },
    });

    const worker = service('worker', {
        source,
        start: 'app queue:work',
        env: { ...shared, ...live, APP_ROLE: 'admin' },
    });

    // Pruning and backups at the SCHEDULE_* times; each task takes a lock, so replicas never double up.
    const scheduler = service('scheduler', {
        source,
        start: 'app schedule:work',
        env: { ...shared, ...live, APP_ROLE: 'admin' },
    });

    return project('cms', {
        resources: [db, cache, site, admin, ssr, worker, scheduler, reverb],
    });
});
