// What happens to a site's module list when the CMS it updates to moved a feature out of the kernel
// into a module. The site had the feature before, so the module is installed to keep what the site
// does; remove it afterwards (`npm run module:remove <name>`) if the site doesn't need it.
//
// cms.modules.json records the CMS version that last wrote it (`cms_version`). The module commands
// (scripts/modules.mjs) add what left the kernel since then before anything else, which also covers
// an update run by an older `cms:update`, and build.rs refuses a list from before the newest such
// release (`KERNEL_LAST_SHRANK`, the same there).

/** Each module that used to be part of the kernel, with the release it left in, in install order. */
export const LEFT_THE_KERNEL = [
    ['passkeys', '1.10.0'],
    ['admin', '2.0.0'],
    ['accounts', '2.0.0'],
    ['media', '2.0.0'],
    ['pages', '2.0.0'],
    ['seo', '1.11.0'],
    ['content_checks', '1.11.0'],
];

/** The newest release that moved a feature out of the kernel. */
export const KERNEL_LAST_SHRANK = LEFT_THE_KERNEL.map(([, release]) => release).reduce((a, b) =>
    before(a, b) ? b : a,
);

/**
 * The modules a site updating from version `from` to version `to` must gain to keep its features:
 * those that left the kernel after `from` and by `to`, and that `installed` doesn't list yet.
 */
export function leftTheKernel(from, to, installed) {
    return LEFT_THE_KERNEL.filter(
        ([name, release]) => before(from, release) && !before(to, release) && !installed.includes(name),
    ).map(([name]) => name);
}

/** `installed` with `added` put first, in their install order, so requirements come before what needs them. */
export function withKernelModules(installed, added) {
    return [...added, ...installed.filter((name) => !added.includes(name))];
}

/** Whether version `a` comes before release `b`. A pre-release (`2.0.0-dev`) counts as its release. */
export function before(a, b) {
    const [x, y] = [a, b].map((version) => version.split('-')[0].split('.').map(Number));
    for (let i = 0; i < 3; i++) if ((x[i] || 0) !== (y[i] || 0)) return (x[i] || 0) < (y[i] || 0);
    return false;
}
