// `npm run test:scripts`: what `npm run cms:update` says an update changes for a site.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { describe, overlap } from './overlap.mjs';

const update = {
    ours: ['modules/media/src/lib.rs', 'resources/js/site/pages/Home.vue', 'Cargo.lock', 'README.md'],
    theirs: [
        'modules/media/src/lib.rs',
        'modules/media/tests/mod.rs',
        'modules/fax/src/lib.rs',
        'modules/pages/tests/mod.rs',
        'resources/js/site/pages/Home.vue',
        'Cargo.lock',
        'docs/upgrading.md',
    ],
    conflicts: ['modules/media/src/lib.rs'],
    modules: ['media', 'pages'],
};

test('an update names the modules it changes and the files both sides changed', () => {
    assert.deepEqual(overlap(update), {
        modules: ['media'],
        elsewhere: ['fax'],
        core: true,
        both: ['modules/media/src/lib.rs', 'resources/js/site/pages/Home.vue'],
        conflicts: ['modules/media/src/lib.rs'],
    });
});

test('the note marks the files the merge stops on', () => {
    const note = describe(overlap(update));
    assert.match(note, /It changes your modules: media\./);
    assert.match(note, /✗ modules\/media\/src\/lib\.rs/);
    assert.match(note, /· resources\/js\/site\/pages\/Home\.vue/);
});

test('a site that changed nothing the update changes is told it merges on its own', () => {
    const note = describe(overlap({ ...update, ours: ['README.md'], conflicts: [] }));
    assert.match(note, /merges on its own/);
});
