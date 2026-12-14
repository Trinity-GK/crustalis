import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { compiledFiles, copySources, missingSources, uncopiedFiles } from './dockerfiles.mjs';

const root = new URL('../..', import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, '$1');

test('the sources of each COPY, without copies from another stage', () => {
    const text = [
        'COPY package.json package-lock.json ./',
        'COPY --chown=node:node resources ./resources',
        'COPY --from=server /usr/local/bin/app /usr/local/bin/app',
        'RUN cp a b',
    ].join('\n');
    assert.deepEqual(copySources(text), ['package.json', 'package-lock.json', 'resources']);
});

test('a source that moved is missing', () => {
    assert.deepEqual(missingSources('COPY Cargo.toml no/such/file.json ./\nCOPY *.md ./', root), ['no/such/file.json']);
});

test("every file the repository's Dockerfiles copy is there", () => {
    for (const file of ['Dockerfile', 'docker/ssr.Dockerfile']) {
        assert.deepEqual(missingSources(readFileSync(`${root}/${file}`, 'utf8'), root), [], file);
    }
});

test('a file the server compiles in must be copied into the stage that runs cargo build', () => {
    const text = [
        'FROM node AS assets',
        'COPY resources ./resources',
        'FROM rust AS server',
        'COPY src ./src',
        'COPY resources/views/site.html ./resources/views/site.html',
        'RUN cargo build --release',
    ].join('\n');
    const files = ['src/lib.rs', 'resources/views/site.html', 'resources/css/site.css'];
    // Copied into the assets stage only, which the server build doesn't see.
    assert.deepEqual(uncopiedFiles(text, files), ['resources/css/site.css']);
});

test('the files the Rust code compiles in are found from where each source file is', () => {
    const files = compiledFiles(root);
    assert.ok(files.includes('resources/views/site.html'), 'the accessibility module reads the site template');
    assert.ok(files.every((file) => !file.includes('..')));
});

test("the repository's Dockerfile copies every file the server compiles in", () => {
    assert.deepEqual(uncopiedFiles(readFileSync(`${root}/Dockerfile`, 'utf8'), compiledFiles(root)), []);
});
