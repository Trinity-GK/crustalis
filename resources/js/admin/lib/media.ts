import type { MediaItem } from '@/shared/types';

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
