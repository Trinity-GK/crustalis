// Preloaded into the SSR server (`node --import ./scripts/lib/ssr-port.mjs bootstrap/ssr/ssr.js`) to
// move it to SSR_PORT. The port is fixed when the bundle is built, and the browser tests need their
// own: another project's SSR server on the usual 13714 renders its own pages, not this site's.

import http from 'node:http';

const port = Number(process.env.SSR_PORT);
const listen = http.Server.prototype.listen;

http.Server.prototype.listen = function (options, ...rest) {
    if (port && options && typeof options === 'object') return listen.call(this, { ...options, port }, ...rest);
    if (port && typeof options === 'number') return listen.call(this, port, ...rest);
    return listen.call(this, options, ...rest);
};
