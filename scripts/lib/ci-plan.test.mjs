import assert from 'node:assert/strict';
import { test } from 'node:test';
import { planFor } from './ci-plan.mjs';

const root = new URL('../..', import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, '$1');

test("a kernel test file runs the kernel's test binary", () => {
    const plan = planFor(['tests/kernel/auth.rs'], root);
    assert.deepEqual([...plan.jobs], ['rust']);
    assert.deepEqual([...plan.rustTests.targets], ['kernel']);
    assert.equal(plan.rustTests.modules.size, 0);
});

test('a test file of its own runs its own binary', () => {
    assert.deepEqual([...planFor(['tests/custom_admin.rs'], root).rustTests.targets], ['custom_admin']);
});

test("a module's code runs its tests, its dependents' and the kernel tests that name it", () => {
    const plan = planFor(['modules/menus/src/lib.rs'], root);
    assert.ok(plan.rustTests.modules.has('menus'));
    assert.ok(plan.rustTests.crates.has('cms-module-menus'));
    // The kernel's data export tests mention pages; whether menus is named depends on the tests.
    const pages = planFor(['modules/pages/src/lib.rs'], root);
    assert.ok(pages.rustTests.targets.has('kernel'), 'the kernel tests name pages');
});

test('kernel code runs every test', () => {
    assert.equal(planFor(['src/app.rs'], root).rustTests, 'all');
});

test("the scripts' own tests need only the quick checks", () => {
    assert.equal(planFor(['scripts/lib/ci-plan.test.mjs'], root).jobs.size, 0);
});

test('a migration or the backup code runs the restore drill', () => {
    for (const file of [
        'database/migrations/2027_01_17_000000_add_source_to_audit_logs.rs',
        'modules/reports/database/migrations/2027_01_18_000000_create_reports_table.rs',
        'src/support/backups.rs',
    ]) {
        assert.ok(planFor([file], root).jobs.has('restore-drill'), file);
    }
    assert.deepEqual([...planFor(['scripts/restore-drill.mjs'], root).jobs], ['restore-drill']);
    assert.ok(!planFor(['modules/menus/src/lib.rs'], root).jobs.has('restore-drill'));
});

test('the fuzz targets are left to their own workflow', () => {
    for (const file of [
        'fuzz/fuzz_targets/page_markdown.rs',
        'fuzz/seeds/import_wordpress/wordpress.xml',
        'scripts/fuzz.mjs',
    ]) {
        assert.equal(planFor([file], root).jobs.size, 0, file);
    }
});
