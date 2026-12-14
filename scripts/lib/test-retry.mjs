// The one `cargo test` failure CI runs again. Laravel for Rust (0.2 and 0.3) claims a test's
// database slot by reading the slot's row and then deleting it, in one transaction. When an earlier
// test's connection to that slot is still finishing, SQLite refuses to turn the read into a write
// at once, without the busy timeout, and the test panics at boot with "database is locked". The
// test never ran, so running it again is safe; any other failure is the test's own.

/** At most this many tests are run again: more points at something other than an unlucky slot. */
export const MOST_RETRIED = 10;

/**
 * The names of the tests that failed in `output` (a `cargo test` run's stdout and stderr), when
 * every failure is a boot that couldn't claim its database; otherwise `null`.
 */
export function bootLockFailures(output) {
    const lines = output.split(/\r?\n/);
    const blocks = new Map();
    let current = null;
    for (const line of lines) {
        const header = line.match(/^---- (\S+) stdout ----$/);
        if (header) {
            current = header[1];
            blocks.set(current, []);
        } else if (line === 'failures:' || line.startsWith('test result:')) {
            current = null;
        } else if (current) {
            blocks.get(current).push(line);
        }
    }
    const failed = [...output.matchAll(/^test result: FAILED\. \d+ passed; (\d+) failed/gm)].reduce(
        (sum, [, count]) => sum + Number(count),
        0,
    );
    const names = [...blocks.keys()];
    const locked = names.filter((name) => {
        const text = blocks.get(name).join('\n');
        return text.includes('the application failed to boot') && text.includes('database is locked');
    });
    const ok = failed > 0 && locked.length === names.length && names.length === failed && failed <= MOST_RETRIED;
    return ok ? locked : null;
}
