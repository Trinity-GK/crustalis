import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { copySources, missingSources } from './dockerfiles.mjs';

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
