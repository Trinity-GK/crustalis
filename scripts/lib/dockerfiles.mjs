// What a Dockerfile copies from the repository, and what the server build needs from it. CI builds
// no image, so a COPY of a file that moved, or a file the Rust code compiles in that the server
// stage never copies, would only fail on the server that builds it; scripts/railway-dockerfiles.mjs
// checks both instead.
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { dirname, join, posix } from 'node:path';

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

/** The stage of `text` that runs `cargo build`, or `null`. */
export function serverStage(text) {
    const stages = text.split(/^(?=FROM )/m);
    return stages.find((stage) => /cargo build/.test(stage)) ?? null;
}

/**
 * The repository files the Rust code at `root` compiles in with `include_str!` or `include_bytes!`,
 * besides tests, as paths from the root.
 */
export function compiledFiles(root) {
    const sources = execFileSync('git', ['ls-files', '*.rs'], { cwd: root, encoding: 'utf8' })
        .split('\n')
        .filter((file) => file && !file.startsWith('tests/') && !file.includes('/tests/'));
    const files = new Set();
    for (const file of sources) {
        const text = readFileSync(join(root, file), 'utf8');
        for (const [, path] of text.matchAll(/include_(?:str|bytes)!\(\s*"([^"]+)"/g)) {
            files.add(posix.normalize(posix.join(dirname(file).replace(/\\/g, '/'), path)));
        }
    }
    return [...files].sort((a, b) => a.localeCompare(b));
}

/** The files of `files` that the stage running `cargo build` in `text` doesn't copy. */
export function uncopiedFiles(text, files) {
    const stage = serverStage(text);
    if (stage === null) return [];
    const copied = copySources(stage).map((source) => source.replace(/\/$/, ''));
    return files.filter(
        (file) => !copied.some((source) => source === '.' || file === source || file.startsWith(`${source}/`)),
    );
}
