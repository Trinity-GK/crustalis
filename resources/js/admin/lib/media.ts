import type { MediaFolder, MediaItem } from '@/shared/types';

export function isImage(item: MediaItem): boolean {
    return item.mime.startsWith('image/');
}

/** What to paste into a page body: an image, or a download link for a document. */
export function mediaMarkdown(item: MediaItem): string {
    if (isImage(item)) return `![${item.alt ?? ''}](${item.urls.large})`;

    const label = (item.alt || item.original_name).replace(/[[\]]/g, '');
    return `[${label}](${item.urls.original})`;
}

/** A short type label for a document, from its file extension: `PDF`, `XLSX`… */
export function fileType(item: MediaItem): string {
    return item.urls.original.split('.').pop()?.toUpperCase() ?? '';
}

/** The media library's folder, search, filters and sort, as the URL and `MediaFilters` carry them. */
export type MediaFilterState = {
    folder: number | null;
    search: string;
    kind: string;
    orientation: string;
    size: string;
    date: string;
    unused: boolean;
    no_alt: boolean;
    sort: string;
};

/** Selects use `any` for "no filter", because a select's item can't have an empty value. */
export const ANY = 'any';

export function emptyFilters(folder: number | null = null): MediaFilterState {
    return {
        folder,
        search: '',
        kind: ANY,
        orientation: ANY,
        size: ANY,
        date: ANY,
        unused: false,
        no_alt: false,
        sort: 'newest',
    };
}

/** Reads the state from a query string (the Media page's URL). */
export function filtersFromUrl(search: string): MediaFilterState {
    const params = new URLSearchParams(search);
    const folder = Number(params.get('folder'));
    const filters = emptyFilters(Number.isInteger(folder) && folder > 0 ? folder : null);
    filters.search = params.get('search') ?? '';
    for (const key of ['kind', 'orientation', 'size', 'date', 'sort'] as const) {
        filters[key] = params.get(key) || filters[key];
    }
    filters.unused = params.get('unused') === 'true';
    filters.no_alt = params.get('no_alt') === 'true';
    return filters;
}

/** The query string parameters, leaving out whatever is at its default. */
export function filterQuery(filters: MediaFilterState): Record<string, string> {
    const query: Record<string, string> = {};
    if (filters.folder) query.folder = String(filters.folder);
    if (filters.search.trim()) query.search = filters.search.trim();
    for (const key of ['kind', 'orientation', 'size', 'date'] as const) {
        if (filters[key] !== ANY) query[key] = filters[key];
    }
    if (filters.unused) query.unused = 'true';
    if (filters.no_alt) query.no_alt = 'true';
    if (filters.sort !== 'newest') query.sort = filters.sort;
    return query;
}

/** The folder and its parents, from the top level down. */
export function folderPath(folders: MediaFolder[], id: number | null): MediaFolder[] {
    const path: MediaFolder[] = [];
    let current = folders.find((folder) => folder.id === id);
    while (current && path.length < folders.length) {
        path.unshift(current);
        current = folders.find((folder) => folder.id === current?.parent_id);
    }
    return path;
}

/** Every folder in tree order, with its depth, for indented lists. */
export function folderTree(
    folders: MediaFolder[],
    parent: number | null = null,
    depth = 0,
): { folder: MediaFolder; depth: number }[] {
    return folders
        .filter((folder) => folder.parent_id === parent)
        .flatMap((folder) => [{ folder, depth }, ...folderTree(folders, folder.id, depth + 1)]);
}
