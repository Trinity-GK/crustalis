/**
 * Where account settings entries sit, in the site's and the admin's account pages: lower comes
 * first, and entries with the same order keep install order. A module's entries
 * (`settings-nav.ts`) default to `modules`, between two-factor and sessions.
 */
export const settingsOrder = { profile: 10, password: 20, twoFactor: 30, modules: 50, sessions: 80, data: 90 } as const;

/** The entries, sorted by `order` (stable). */
export function sortSettings<T extends { order?: number }>(entries: T[]): T[] {
    return entries
        .map((entry, index) => ({ entry, index }))
        .sort(
            (a, b) =>
                (a.entry.order ?? settingsOrder.modules) - (b.entry.order ?? settingsOrder.modules) ||
                a.index - b.index,
        )
        .map(({ entry }) => entry);
}
