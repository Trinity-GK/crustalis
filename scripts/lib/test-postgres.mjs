// A PostgreSQL server for the tests, the database sites run on in production: a Docker container
// kept between runs (`crustalis-test-postgres`, on 127.0.0.1 only, data in memory, durability off
// for speed). `TEST_DATABASE_URL` points the tests at it (src/testing.rs); each test then borrows a
// database of its own on it, as it does a SQLite file otherwise.

import { spawnSync } from 'node:child_process';

export const CONTAINER = 'crustalis-test-postgres';
export const PORT = Number(process.env.TEST_POSTGRES_PORT) || 54330;
export const URL = `postgres://postgres@127.0.0.1:${PORT}/crustalis`;

/** Whether Docker is installed and running. */
export function hasDocker() {
    return spawnSync('docker', ['info'], { stdio: 'ignore' }).status === 0;
}

/** Starts the container (or the stopped one), waits until it takes connections, and returns its URL. */
export function testPostgres() {
    const state = docker(['inspect', '-f', '{{.State.Running}}', CONTAINER]);
    if (state.status !== 0) {
        const started = docker([
            'run',
            '--detach',
            '--name',
            CONTAINER,
            '--publish',
            `127.0.0.1:${PORT}:5432`,
            // Only reachable from this machine, so no password; the data never touches the disk.
            '--env',
            'POSTGRES_HOST_AUTH_METHOD=trust',
            '--env',
            'POSTGRES_DB=crustalis',
            '--tmpfs',
            '/var/lib/postgresql/data',
            'postgres:16-alpine',
            // Test data needn't survive a crash. Rebuilding a test database drops ~250 tables in one
            // statement, which needs more locks than the default.
            ...[
                'fsync=off',
                'synchronous_commit=off',
                'full_page_writes=off',
                'max_connections=400',
                'max_locks_per_transaction=1024',
            ].flatMap((setting) => ['-c', setting]),
        ]);
        if (started.status !== 0) throw new Error(`Couldn't start ${CONTAINER}: ${started.stderr}`);
    } else if (state.stdout.trim() !== 'true') {
        docker(['start', CONTAINER]);
    }
    for (let attempt = 0; attempt < 60; attempt++) {
        // `pg_isready` alone answers while the image's first start still runs its setup.
        const ready = docker(['exec', CONTAINER, 'psql', '-U', 'postgres', '-d', 'crustalis', '-c', 'select 1']);
        if (ready.status === 0) return URL;
        spawnSync(process.execPath, ['-e', 'setTimeout(() => {}, 500)']);
    }
    throw new Error(`${CONTAINER} didn't start taking connections.`);
}

function docker(args) {
    // Git Bash on Windows would turn the container's paths into Windows ones.
    return spawnSync('docker', args, { encoding: 'utf8', env: { ...process.env, MSYS_NO_PATHCONV: '1' } });
}
