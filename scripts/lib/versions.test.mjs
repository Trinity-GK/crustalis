import assert from 'node:assert/strict';
import { test } from 'node:test';
import { compareVersions, isStable, newestRelease, parseVersion } from './versions.mjs';

test('stable releases have no suffix', () => {
    assert.ok(isStable('v2.4.0'));
    assert.ok(!isStable('v2.4.0-rc.1'));
    assert.ok(!isStable('2.4.0'));
    assert.ok(!isStable('latest'));
    assert.equal(parseVersion('nonsense'), undefined);
});

test('versions sort as Semantic Versioning says', () => {
    const sorted = ['v2.4.0', 'v2.3.2', 'v2.4.0-rc.10', 'v2.4.0-rc.2', 'v2.10.0', 'v2.4.0-beta.1', 'v2.4.0-rc.1'].sort(
        compareVersions,
    );
    assert.deepEqual(sorted, [
        'v2.3.2',
        'v2.4.0-beta.1',
        'v2.4.0-rc.1',
        'v2.4.0-rc.2',
        'v2.4.0-rc.10',
        'v2.4.0',
        'v2.10.0',
    ]);
    assert.equal(compareVersions('2.4.0', 'v2.4.0'), 0);
});

test('updates take the newest stable release unless asked for release candidates', () => {
    const tags = ['v2.3.2', 'v2.4.0-rc.1', 'v2.3.1', 'not-a-release'];
    assert.equal(newestRelease(tags), 'v2.3.2');
    assert.equal(newestRelease(tags, { pre: true }), 'v2.4.0-rc.1');
    assert.equal(newestRelease([...tags, 'v2.4.0'], { pre: true }), 'v2.4.0');
    assert.equal(newestRelease(['v2.4.0-rc.1']), undefined);
});
