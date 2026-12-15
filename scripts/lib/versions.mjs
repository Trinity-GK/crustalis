// CMS versions and their tags. A stable release is `vX.Y.Z`; a release candidate or other
// pre-release has a suffix, `vX.Y.Z-rc.N`, sorts before the release it leads to, and is only taken
// when asked for (docs/upgrading.md#stable-releases-and-release-candidates).

/** `2.4.0-rc.1` (or `v2.4.0-rc.1`) as numbers and pre-release parts, or undefined. */
export function parseVersion(version) {
    const match = /^v?(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z.-]+))?(?:\+[0-9A-Za-z.-]+)?$/.exec(version.trim());
    if (!match) return undefined;
    return {
        numbers: match.slice(1, 4).map(Number),
        pre: match[4] ? match[4].split('.') : [],
    };
}

/** Whether `tag` names a stable release: `v2.4.0`, not `v2.4.0-rc.1`. */
export function isStable(tag) {
    return parseVersion(tag)?.pre.length === 0 && tag.startsWith('v');
}

/** Semantic Versioning precedence: negative when `a` comes before `b`. Unreadable versions come first. */
export function compareVersions(a, b) {
    const [x, y] = [parseVersion(a), parseVersion(b)];
    if (!x || !y) return (x ? 1 : 0) - (y ? 1 : 0);
    for (let i = 0; i < 3; i++) if (x.numbers[i] !== y.numbers[i]) return x.numbers[i] - y.numbers[i];
    // A release comes after its own pre-releases.
    if (!x.pre.length || !y.pre.length) return y.pre.length - x.pre.length;
    for (let i = 0; i < Math.max(x.pre.length, y.pre.length); i++) {
        const [p, q] = [x.pre[i], y.pre[i]];
        if (p === undefined || q === undefined) return p === undefined ? -1 : 1;
        if (p === q) continue;
        const [pn, qn] = [/^\d+$/.test(p), /^\d+$/.test(q)];
        if (pn && qn) return Number(p) - Number(q);
        if (pn !== qn) return pn ? -1 : 1;
        return p < q ? -1 : 1;
    }
    return 0;
}

/** The newest release among `tags`: stable ones only, unless `pre` lets in release candidates. */
export function newestRelease(tags, { pre = false } = {}) {
    return tags
        .filter((tag) => parseVersion(tag) && tag.startsWith('v') && (pre || isStable(tag)))
        .sort((a, b) => compareVersions(b, a))[0];
}
