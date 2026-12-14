import assert from 'node:assert/strict';
import { test } from 'node:test';
import { MOST_RETRIED, bootLockFailures } from './test-retry.mjs';

const locked = (name) => `---- ${name} stdout ----
thread '${name}' (1) panicked at laravel-rust-0.2.0\\src\\foundation\\mod.rs:264:13:
the application failed to boot: booting \`laravel::db::provider::DatabaseServiceProvider\` failed: the SQLite database is locked by another connection's write, and the busy timeout passed: database is locked (Connection: sqlite, Driver: SQLite, SQL: DELETE FROM refreshed_database WHERE fingerprint = ?)
`;
const result = (passed, failed) =>
    `test result: FAILED. ${passed} passed; ${failed} failed; 0 ignored; 0 measured; 0 filtered out; finished in 21.35s`;
const run = (blocks, names) => `running 717 tests
...
failures:

${blocks.join('\n')}
failures:
${names.map((name) => `    ${name}`).join('\n')}

${result(717 - names.length, names.length)}
`;

test('tests that only failed to claim their database are run again', () => {
    const output = run(
        [locked('webhooks::hooks_1'), locked('web_app::pwa_1')],
        ['webhooks::hooks_1', 'web_app::pwa_1'],
    );
    assert.deepEqual(bootLockFailures(output), ['webhooks::hooks_1', 'web_app::pwa_1']);
});

test('a failure of its own fails the run', () => {
    const own = `---- insights::insights_1 stdout ----
thread 'insights::insights_1' (2) panicked at modules\\insights\\tests\\mod.rs:53:5:
[]
`;
    const output = run([locked('webhooks::hooks_1'), own], ['webhooks::hooks_1', 'insights::insights_1']);
    assert.equal(bootLockFailures(output), null);
});

test('a lock inside a test, after it booted, is the test’s own', () => {
    const inside = `---- pages::save_1 stdout ----
thread 'pages::save_1' (3) panicked at modules\\pages\\tests\\mod.rs:9:5:
called \`Result::unwrap()\` on an \`Err\` value: database is locked
`;
    assert.equal(bootLockFailures(run([inside], ['pages::save_1'])), null);
});

test('failures without their output, such as a crashed test binary, fail the run', () => {
    assert.equal(bootLockFailures(`${result(716, 1)}\nerror: test failed`), null);
    assert.equal(bootLockFailures('error: could not compile `crustalis`'), null);
});

test('failures are counted across test binaries', () => {
    const first = run([locked('a::one')], ['a::one']);
    const second = run([locked('b::two')], ['b::two']);
    assert.deepEqual(bootLockFailures(`${first}\n${second}`), ['a::one', 'b::two']);
    const unexplained = `${first}\n${result(10, 1)}`;
    assert.equal(bootLockFailures(unexplained), null);
});

test('too many is not bad luck', () => {
    const names = Array.from({ length: MOST_RETRIED + 1 }, (_, i) => `x::t${i}`);
    assert.equal(bootLockFailures(run(names.map(locked), names)), null);
});
