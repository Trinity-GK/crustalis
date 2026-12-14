// What a Dockerfile copies from the repository. CI builds no image, so a COPY of a file that moved
// would only fail on the server that builds it; scripts/railway-dockerfiles.mjs checks this instead.
import { existsSync } from 'node:fs';
import { join } from 'node:path';

/** The repository paths `text`'s COPY instructions read, leaving out copies from another stage. */
export function copySources(text) {
    return text
        .replace(/\\\n/g, ' ')
        .split('\n')
        .map((line) => line.trim().split(/\s+/))
        .filter(([instruction, ...args]) => instruction === 'COPY' && !args.some((arg) => arg.startsWith('--from=')))
        .flatMap(([, ...args]) => args.filter((arg) => !arg.startsWith('--')).slice(0, -1));
}

/** The sources in `text` that aren't in the repository at `root` (patterns are left to Docker). */
export function missingSources(text, root) {
    return copySources(text).filter((source) => !/[*?[]/.test(source) && !existsSync(join(root, source)));
}
