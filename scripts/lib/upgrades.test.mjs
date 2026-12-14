// `npm run test:scripts`: the module list `npm run cms:update` gives a site.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { KERNEL_LAST_SHRANK, before, leftTheKernel, whyAdded, withKernelModules } from './upgrades.mjs';

test('a 1.10 site gains every feature that left the kernel in 2.0', () => {
    assert.deepEqual(leftTheKernel('1.10.0', '2.0.0', ['passkeys', 'menus']), [
        'admin',
        'accounts',
        'media',
        'pages',
        'seo',
        'content_checks',
    ]);
});

test('a site older than 1.10 gains passkeys too', () => {
    assert.ok(leftTheKernel('1.9.0', '2.0.0', []).includes('passkeys'));
});

test('a module the site already has, or removed after it became one, stays as it is', () => {
    assert.deepEqual(
        leftTheKernel('1.10.0', '2.0.0', ['admin', 'accounts', 'media', 'pages', 'seo', 'content_checks']),
        [],
    );
    assert.ok(!leftTheKernel('1.10.0', '2.0.0', []).includes('passkeys'));
    assert.deepEqual(leftTheKernel('2.0.0-dev', '2.0.0', []), []);
    assert.deepEqual(leftTheKernel('2.0.0', '2.1.0', []), []);
});

test('an update within 1.x adds only what left the kernel in it', () => {
    assert.deepEqual(leftTheKernel('1.10.0', '1.11.0', []), ['seo', 'content_checks']);
    assert.deepEqual(leftTheKernel('1.9.0', '1.10.0', []), ['passkeys']);
});

test('a site with seo gains the sitemap module that took its sitemap over', () => {
    assert.deepEqual(leftTheKernel('2.1.0', '2.2.0', ['pages', 'seo']), ['sitemap']);
    assert.deepEqual(leftTheKernel('2.1.0', '2.2.0', ['pages']), []);
    assert.deepEqual(leftTheKernel('2.1.0', '2.2.0', ['pages', 'seo', 'sitemap']), []);
    assert.deepEqual(leftTheKernel('2.2.0', '2.3.0', ['pages', 'seo']), []);
    assert.deepEqual(leftTheKernel('2.1.0', '2.1.5', ['pages', 'seo']), []);
    assert.ok(leftTheKernel('1.10.0', '2.2.0', []).includes('sitemap'), 'seo, built in, comes with it');
    assert.ok(!leftTheKernel('1.10.0', '2.0.0', []).includes('sitemap'));
    assert.match(whyAdded('sitemap'), /"seo" module in CMS 2\.2\.0/);
    assert.match(whyAdded('admin'), /since CMS 2\.0\.0/);
});

test('added modules come first, in install order', () => {
    assert.deepEqual(withKernelModules(['menus', 'pages'], ['media', 'pages']), ['media', 'pages', 'menus']);
});

test('a pre-release counts as its release', () => {
    assert.ok(before('1.10.0', '2.0.0'));
    assert.ok(!before('2.0.0-dev', '2.0.0'));
    assert.ok(before('1.9.9', '1.10.0'));
    assert.ok(!before('2.0.0', '2.0.0'));
});

test('the build refuses lists from before the same release', () => {
    assert.equal(KERNEL_LAST_SHRANK, '2.0.0');
    const build = readFileSync(new URL('../../build.rs', import.meta.url), 'utf8');
    assert.ok(
        build.includes(`const KERNEL_LAST_SHRANK: &str = "${KERNEL_LAST_SHRANK}";`),
        'build.rs has another release',
    );
});
