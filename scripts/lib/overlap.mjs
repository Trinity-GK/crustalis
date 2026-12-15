// What a CMS update means for a site's own copy, for `npm run cms:update` to show before it merges:
// the site's modules it changes, and the files the site changed itself that it changes too, those
// git can't merge on its own first. Admin → System says the same from the release notes, without
// the site's own changes, which only its repository knows (src/support/updates.rs).

// Rebuilt or regenerated after every update, so a change on both sides needs nobody unless the
// merge stops on it.
const REBUILT = [
    'Cargo.lock',
    'package-lock.json',
    'cms.modules.json',
    'resources/js/shared/generated/',
    'resources/js/shared/routes.ts',
];

/**
 * @param {object} changes
 * @param {string[]} changes.ours Files the site changed since the CMS it last merged.
 * @param {string[]} changes.theirs Files the update changes since then.
 * @param {string[] | null} changes.conflicts Files the merge would stop on, or null when unknown.
 * @param {string[]} changes.modules The site's modules (cms.modules.json).
 */
export function overlap({ ours, theirs, conflicts, modules }) {
    const changedByUs = new Set(ours);
    const stops = new Set(conflicts ?? []);
    const byName = (a, b) => a.localeCompare(b);
    const changed = new Set();
    let core = false;
    for (const file of theirs) {
        const module = /^modules\/([^/]+)\/(?!tests\/)/.exec(file)?.[1];
        if (module) changed.add(module);
        else core ||= /^(src|crates|database|resources|app)\//.test(file);
    }

    return {
        modules: [...changed].filter((name) => modules.includes(name)).sort(byName),
        elsewhere: [...changed].filter((name) => !modules.includes(name)).sort(byName),
        core,
        both: theirs.filter(
            (file) =>
                changedByUs.has(file) && (stops.has(file) || !REBUILT.some((rebuilt) => file.startsWith(rebuilt))),
        ),
        conflicts,
    };
}

/** The note `cms:update` shows. */
export function describe({ modules, elsewhere, core, both, conflicts }) {
    const lines = [];
    if (modules.length) lines.push(`It changes your modules: ${modules.join(', ')}.`);
    if (core) lines.push('It changes the CMS core.');
    if (elsewhere.length) lines.push(`It also changes modules this site doesn't have: ${elsewhere.join(', ')}.`);

    if (!both.length) {
        lines.push('', 'None of the files you changed yourself: it merges on its own.');
    } else {
        const stops = new Set(conflicts ?? []);
        lines.push('', `Files you changed that it changes too (${both.length}):`);
        lines.push(...both.map((file) => `  ${stops.has(file) ? '✗' : '·'} ${file}`));
        lines.push(
            conflicts === null
                ? "Git here can't tell in advance which will conflict (it needs git 2.38 or newer)."
                : conflicts.length
                  ? '✗ marks those the merge will stop on, for you to fix. The rest merge on their own, but check them.'
                  : 'They merge on their own, but check them afterwards.',
        );
    }

    return lines.join('\n');
}
