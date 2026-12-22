// Writes docker/railway/app.Dockerfile and ssr.Dockerfile, which Railway builds: its builder
// refuses BuildKit cache mounts unless each is named after one service, so these are the repository's
// Dockerfiles without them. CI runs this and fails when the files are out of date.
//   app.Dockerfile  the Dockerfile
//   ssr.Dockerfile  docker/ssr.Dockerfile
// The app also logs JSON lines there: Railway shows plain text on stderr as errors, and takes a JSON
// line's own level. It stays on stderr, because the scheduler discards its commands' stdout.
// `--quiet` leaves out what the server prints for people, which would show as errors too. The admin runs
// the scheduled tasks itself, because a scheduler of its own costs as much memory as another server.
// It also checks that docker/ssr.Dockerfile builds its bundle exactly like the Dockerfile's frontend
// stage, so the two images can't drift apart, that every file they copy is in the repository, and
// that the server stage copies every file the Rust code compiles in.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { compiledFiles, missingSources, uncopiedFiles } from './lib/dockerfiles.mjs';

const header = (source) =>
    `# Made from ${source} by scripts/railway-dockerfiles.mjs, for Railway, which refuses cache mounts.\n` +
    `# Don't edit: change ${source} and run \`npm run railway:dockerfiles\`.\n\n`;

function read(file) {
    return readFileSync(file, 'utf8').replace(/\r\n/g, '\n');
}

function withoutCacheMounts(text) {
    return text
        .replace(/^# syntax=[^\n]*\n#?\n?/, '')
        .replace(/^\s*--mount=type=cache,\S+\s*\\\n/gm, '')
        .replace(/RUN (--mount=type=cache,\S+\s+)+/g, 'RUN ');
}

function forRailway(text) {
    return [
        ['LOG_CHANNEL=stderr \\\n', 'LOG_CHANNEL=stderr \\\n    LOG_FORMAT=json \\\n    SCHEDULE_IN_SERVER=true \\\n'],
        ['\nCMD ["app"]\n', '\nCMD ["app", "--quiet"]\n'],
    ].reduce((result, [from, to]) => {
        if (!result.includes(from)) {
            throw new Error(`the Dockerfile no longer has ${from.trim()}: update scripts/railway-dockerfiles.mjs`);
        }
        return result.replace(from, to);
    }, text);
}

/** The commands of the stage named `assets`, without comments. */
function assetsStage(text) {
    const start = text.indexOf('FROM node:');
    const end = text.indexOf('\nFROM ', start + 1);
    if (start === -1 || end === -1 || !text.slice(start, end).includes(' AS assets')) {
        throw new Error('no `FROM node:… AS assets` stage: update scripts/railway-dockerfiles.mjs');
    }
    return text
        .slice(start, end)
        .split('\n')
        .filter((line) => line.trim() !== '' && !line.trim().startsWith('#'))
        .join('\n');
}

const app = read('Dockerfile');
const ssr = read('docker/ssr.Dockerfile');
if (assetsStage(app) !== assetsStage(ssr)) {
    console.error(
        "docker/ssr.Dockerfile's `assets` stage differs from the Dockerfile's: copy the Dockerfile's into it.",
    );
    process.exit(1);
}

for (const [file, text] of [
    ['Dockerfile', app],
    ['docker/ssr.Dockerfile', ssr],
]) {
    const missing = missingSources(text, '.');
    if (missing.length > 0) {
        console.error(`${file} copies what isn't in the repository: ${missing.join(', ')}`);
        process.exit(1);
    }
}

const uncopied = uncopiedFiles(app, compiledFiles('.'));
if (uncopied.length > 0) {
    console.error(`The Dockerfile's server stage doesn't copy what the Rust code compiles in: ${uncopied.join(', ')}`);
    process.exit(1);
}

mkdirSync('docker/railway', { recursive: true });
for (const [file, source, text] of [
    ['docker/railway/app.Dockerfile', 'Dockerfile', forRailway(app)],
    ['docker/railway/ssr.Dockerfile', 'docker/ssr.Dockerfile', ssr],
]) {
    const output = header(source) + withoutCacheMounts(text).trimStart();
    if (output.includes('--mount=type=cache')) throw new Error(`${file}: a cache mount is left`);
    writeFileSync(file, output);
}
console.log('Wrote docker/railway/app.Dockerfile and docker/railway/ssr.Dockerfile');
