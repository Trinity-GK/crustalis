// Serves the media bucket at MEDIA_URL. Railway buckets are private, so the site's images come
// through this: a Railway function (Bun) that deploy/railway/railway.ts deploys with the bucket's
// credentials. Read-only, and only the media bucket: backups live in another one.
import { S3Client } from 'bun';

const bucket = new S3Client({
    accessKeyId: Bun.env.BUCKET_ACCESS_KEY_ID,
    secretAccessKey: Bun.env.BUCKET_SECRET_ACCESS_KEY,
    bucket: Bun.env.BUCKET_NAME,
    endpoint: Bun.env.BUCKET_ENDPOINT,
    region: Bun.env.BUCKET_REGION ?? 'auto',
});

// Uploads are user content: never let one run as a page on this origin (an SVG with a script).
const headers = {
    'content-security-policy': "default-src 'none'; img-src 'self'; style-src 'unsafe-inline'; sandbox",
    'x-content-type-options': 'nosniff',
    'access-control-allow-origin': '*',
};

Bun.serve({
    port: Number(Bun.env.PORT ?? 3000),
    async fetch(request) {
        if (request.method !== 'GET' && request.method !== 'HEAD') {
            return new Response(null, { status: 405, headers: { ...headers, allow: 'GET, HEAD' } });
        }
        const key = keyOf(request);
        if (!key) {
            return notFound();
        }

        const file = bucket.file(key);
        const stat = await file.stat().catch(() => null);
        if (!stat) return notFound();
        if (request.headers.get('if-none-match') === stat.etag) {
            return new Response(null, { status: 304, headers: { ...headers, etag: stat.etag } });
        }

        return new Response(request.method === 'HEAD' ? null : file.stream(), {
            headers: {
                ...headers,
                'content-type': stat.type || 'application/octet-stream',
                'content-length': String(stat.size),
                'last-modified': stat.lastModified.toUTCString(),
                etag: stat.etag,
                // A day: the CMS writes new names for new files, but may rewrite an image's sizes.
                'cache-control': 'public, max-age=86400',
            },
        });
    },
});

/** The object key the path names, or nothing for an empty, malformed or climbing one. */
function keyOf(request: Request): string | null {
    let key: string;
    try {
        key = decodeURIComponent(new URL(request.url).pathname).replace(/^\/+/, '');
    } catch {
        return null;
    }
    return key !== '' && key.split('/').every((part) => part !== '..' && part !== '' && part !== '.') ? key : null;
}

function notFound(): Response {
    return new Response('Not found', { status: 404, headers });
}
