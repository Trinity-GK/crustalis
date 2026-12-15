// A backup and restore drill (`npm run drill:restore`): proves that a backup brings a database back
// exactly as it was, on a throwaway database, with the same commands an operator would run.
//
//   npm run drill:restore                SQLite, in storage/app/restore-drill.sqlite
//   npm run drill:restore -- --postgres  PostgreSQL, in a database of its own on the test server
//                                        (scripts/lib/test-postgres.mjs; DRILL_POSTGRES_URL to use
//                                        another server, whose database it names is wiped)
//
// It migrates a fresh database and fills it with the demo content, takes an encrypted backup
// (`backup:run`), changes the database, restores the backup (`backup:restore --force`) and checks
// that every table holds exactly what it held at the backup. Then it restores the copy the restore
// saved first, to prove a restore can itself be undone. The binary comes from DRILL_BINARY, or is
// built. PostgreSQL needs `pg_dump`, `pg_restore` and `psql` on the PATH, as production backups do.

import { spawnSync } from 'node:child_process';
import { createHash, randomBytes } from 'node:crypto';
import { rmSync } from 'node:fs';
import { join } from 'node:path';
import { stripVTControlCharacters } from 'node:util';
import { testPostgres } from './lib/test-postgres.mjs';

const postgres = process.argv.includes('--postgres');
const SQLITE_FILE = 'storage/app/restore-drill.sqlite';
const BACKUPS = 'storage/app/private/backups';
/** The backups the drill made, removed when it ends. */
const created = [];
let binary;
let url;
let env;

try {
    binary = process.env.DRILL_BINARY ?? build();
    url = postgres ? freshPostgres() : freshSqlite();
    drill();
} catch (error) {
    console.error(`\nrestore drill: ${error.message}`);
    process.exitCode = 1;
} finally {
    for (const name of created) rmSync(join(BACKUPS, name), { force: true });
    if (!postgres) removeSqlite();
}

function drill() {
    env = {
        ...process.env,
        APP_ENV: 'local',
        DB_CONNECTION: postgres ? 'pgsql' : 'sqlite',
        DATABASE_URL: url,
        CACHE_STORE: 'memory',
        SESSION_DRIVER: 'memory',
        QUEUE_CONNECTION: 'sync',
        BROADCAST_CONNECTION: 'log',
        MAIL_MAILER: 'log',
        SEARCH_ENGINE: 'database',
        BACKUP_DISK: 'local',
        BACKUP_OFFSITE_DISK: '',
        BACKUP_KEEP: '100',
        BACKUP_KEEP_DAYS: '',
        // Encrypted, as production backups should be, so decryption is part of the drill.
        BACKUP_ENCRYPTION_KEY: randomBytes(32).toString('base64'),
    };

    if (postgres) {
        const client = spawnSync('pg_restore', ['--version'], { encoding: 'utf8' }).stdout.trim();
        console.log(`${client}, server ${query('SHOW server_version').trim()}`);
    }

    step('Migrating a fresh database and adding the demo content');
    app(['migrate', '--force']);
    app(['db:seed', 'demo']);
    const atBackup = fingerprint();
    const rows = Object.values(atBackup).reduce((sum, table) => sum + table.rows, 0);
    if (rows === 0) fail('The demo content added no rows, so there is nothing to prove.');

    step(`Backing up ${Object.keys(atBackup).length} tables, ${rows} rows`);
    const backup = backupName(app(['backup:run']), /Backup (\S+) created/);
    created.push(backup);

    step('Changing the database after the backup');
    sql(`UPDATE users SET name = 'Changed after the backup'`);
    sql('DELETE FROM audit_logs');
    const changed = fingerprint();
    if (same(atBackup, changed)) fail('The changes made no difference, so the drill proves nothing.');

    step(`Restoring ${backup}`);
    const saved = backupName(app(['backup:restore', backup, '--force']), /saved as (\S+?)\.?$/m);
    created.push(saved);
    compare(atBackup, fingerprint(), 'after the restore');
    app(['migrate', '--force']);
    compare(atBackup, fingerprint(), 'after migrating the restored database');

    step(`Undoing the restore with ${saved}`);
    created.push(backupName(app(['backup:restore', saved, '--force']), /saved as (\S+?)\.?$/m));
    compare(changed, fingerprint(), 'after undoing the restore');

    console.log(`\nThe drill passed on ${postgres ? 'PostgreSQL' : 'SQLite'}: the backup restored every row.`);
}

function build() {
    const built = spawnSync('cargo', ['build', '--quiet', '--locked'], { stdio: 'inherit' });
    if (built.status !== 0) fail('The build failed.');
    const target = process.env.CARGO_TARGET_DIR ?? 'target';
    return join(target, 'debug', process.platform === 'win32' ? 'crustalis.exe' : 'crustalis');
}

function freshSqlite() {
    removeSqlite();
    // No write-ahead log: a SQLite restore swaps the file, and refuses while a log is live.
    return `sqlite://${SQLITE_FILE}?mode=rwc`;
}

function removeSqlite() {
    for (const file of [SQLITE_FILE, `${SQLITE_FILE}-wal`, `${SQLITE_FILE}-shm`, `${SQLITE_FILE}-journal`]) {
        rmSync(file, { force: true });
    }
}

function freshPostgres() {
    if (process.env.DRILL_POSTGRES_URL) {
        const given = process.env.DRILL_POSTGRES_URL;
        psql(given, 'DROP SCHEMA public CASCADE; CREATE SCHEMA public;');
        return given;
    }
    const server = testPostgres();
    psql(server, 'DROP DATABASE IF EXISTS restore_drill WITH (FORCE)');
    psql(server, 'CREATE DATABASE restore_drill');
    return server.replace(/\/[^/]*$/, '/restore_drill');
}

/** Every table's row count and a hash of its rows, by name. */
function fingerprint() {
    const tables = postgres
        ? query(`SELECT tablename FROM pg_tables WHERE schemaname = 'public' ORDER BY tablename`)
        : query(`SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name`);
    const result = {};
    for (const table of tables.split('\n').filter(Boolean)) {
        const quoted = `"${table.replaceAll('"', '""')}"`;
        const rows = postgres
            ? query(`SELECT row_to_json(t)::text FROM ${quoted} t ORDER BY 1`)
            : query(`SELECT json_array(${columns(table)}) FROM ${quoted} ORDER BY 1`);
        const lines = rows.split('\n').filter(Boolean);
        result[table] = { rows: lines.length, hash: createHash('sha256').update(rows).digest('hex') };
    }
    return result;
}

/** A SQLite table's columns, quoted and joined, for `json_array`. */
function columns(table) {
    return query(`SELECT name FROM pragma_table_info('${table.replaceAll("'", "''")}')`)
        .split('\n')
        .filter(Boolean)
        .map((column) => `"${column.replaceAll('"', '""')}"`)
        .join(', ');
}

function same(a, b) {
    return JSON.stringify(a) === JSON.stringify(b);
}

function compare(expected, actual, when) {
    const differ = [...new Set([...Object.keys(expected), ...Object.keys(actual)])].filter(
        (table) => !same(expected[table], actual[table]),
    );
    if (differ.length) {
        const detail = differ.map(
            (table) =>
                `  ${table}: ${expected[table]?.rows ?? 'no table'} rows expected, ${actual[table]?.rows ?? 'no table'}`,
        );
        fail(`The database isn't as it was ${when}:\n${detail.join('\n')}`);
    }
    console.log(`  Every table matches ${when}.`);
}

/** Runs the CMS and returns what it printed. */
function app(args) {
    const result = spawnSync(binary, args, { env, encoding: 'utf8' });
    const output = `${result.stdout}${result.stderr}`;
    if (result.status !== 0) fail(`${args.join(' ')} failed:\n${output}`);
    return stripVTControlCharacters(output);
}

function backupName(output, pattern) {
    const name = pattern.exec(output)?.[1];
    if (!name) fail(`Couldn't find the backup's name in:\n${output}`);
    return name;
}

function sql(statement) {
    query(statement);
}

/** Runs SQL on the drill's database and returns the rows, one per line. */
function query(statement) {
    return postgres ? psql(url, statement) : sqlite(statement);
}

function psql(target, statement) {
    const result = spawnSync('psql', ['--no-psqlrc', '-v', 'ON_ERROR_STOP=1', '-At', '-d', target, '-c', statement], {
        encoding: 'utf8',
    });
    if (result.error) fail('psql is needed for the PostgreSQL drill (install the PostgreSQL client).');
    if (result.status !== 0) fail(`psql: ${result.stderr}`);
    return result.stdout;
}

function sqlite(statement) {
    // node:sqlite, so the drill needs no sqlite3 command. Each read opens the file anew, and closes
    // it before the CMS swaps it.
    const script = `
        const { DatabaseSync } = require('node:sqlite');
        const db = new DatabaseSync(process.argv[1]);
        const statement = process.argv[2];
        if (/^\\s*select/i.test(statement)) {
            for (const row of db.prepare(statement).all()) {
                console.log(Object.values(row)[0]);
            }
        } else {
            db.exec(statement);
        }
        db.close();`;
    const result = spawnSync(process.execPath, ['--no-warnings', '-e', script, SQLITE_FILE, statement], {
        encoding: 'utf8',
    });
    if (result.status !== 0) fail(`SQLite: ${result.stderr}`);
    return result.stdout;
}

function step(message) {
    console.log(`\n${message}`);
}

function fail(message) {
    throw new Error(message);
}
