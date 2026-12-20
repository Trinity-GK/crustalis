// `npm run fuzz [-- target …] [-- --seconds N]`: runs the fuzz targets in fuzz/ one after another,
// each for N seconds (60 by default), with cargo-fuzz on the toolchain in rust-toolchain.toml. A
// target's corpus grows in fuzz/corpus/<target> from the committed seeds in fuzz/seeds/<target>;
// an input that fails is saved in fuzz/artifacts/<target>/ and the run stops there. See
// docs/testing.md#fuzzing. Needs `cargo install cargo-fuzz`.

import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync } from 'node:fs';

const args = process.argv.slice(2);
const at = args.indexOf('--seconds');
const seconds = at === -1 ? 60 : Number(args.splice(at, 2)[1]);
if (!Number.isInteger(seconds) || seconds < 1) {
    console.error('--seconds takes a whole number of seconds.');
    process.exit(2);
}

const all = [...readFileSync('fuzz/Cargo.toml', 'utf8').matchAll(/^name = "([a-z_]+)"\npath = "fuzz_targets\//gm)].map(
    (match) => match[1],
);
const targets = args.length > 0 ? args : all;
const unknown = targets.filter((target) => !all.includes(target));
if (unknown.length > 0) {
    console.error(`No fuzz target called ${unknown.join(', ')}. The targets: ${all.join(', ')}.`);
    process.exit(2);
}

// No sanitizer: the code is safe Rust, and AddressSanitizer would need a nightly toolchain. Debug
// assertions are on, so an overflow fails as it would in a test.
// For this machine's own target: a cargo-fuzz built for musl (as cargo-binstall fetches it) would
// otherwise build for musl, which the toolchain doesn't have.
const host = spawnSync('rustc', ['-vV'], { encoding: 'utf8' }).stdout?.match(/^host: (\S+)$/m)?.[1];
if (!host) {
    console.error('rustc -vV names no host target; is Rust installed?');
    process.exit(2);
}
const run = (command, ...rest) =>
    spawnSync('cargo', ['fuzz', command, '--target', host, '--sanitizer', 'none', '--debug-assertions', ...rest], {
        stdio: 'inherit',
    });

const built = run('build');
if (built.status !== 0) {
    process.exit(built.status ?? 1);
}
for (const target of targets) {
    mkdirSync(`fuzz/corpus/${target}`, { recursive: true });
    console.log(`\n${target}: ${seconds}s`);
    const result = run(
        'run',
        target,
        `fuzz/corpus/${target}`,
        ...(existsSync(`fuzz/seeds/${target}`) ? [`fuzz/seeds/${target}`] : []),
        '--',
        `-max_total_time=${seconds}`,
        // A slow input is as much a finding as a crash: a request that takes this long is a way to tie up the server.
        '-timeout=10',
        '-rss_limit_mb=4096',
        '-max_len=262144',
    );
    if (result.status !== 0) {
        console.error(`\n${target} failed: the input that failed it, if any, is in fuzz/artifacts/${target}/.`);
        process.exit(result.status ?? 1);
    }
}
