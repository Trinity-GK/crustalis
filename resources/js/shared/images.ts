// The widths `/img` makes (src/support/images.rs WIDTHS; a Rust test keeps the two lists equal) and
// the srcset for them, matching `Media::srcset` on the server.
export const WIDTHS = [320, 640, 960, 1280, 1600, 1920, 2560] as const;

export interface ImageSource {
    id: number;
    width: number;
    mime: string;
}

const EXTENSIONS: Record<string, string> = {
    'image/jpeg': 'jpg',
    'image/png': 'png',
    'image/gif': 'gif',
    'image/webp': 'webp',
};

export function extensionOf(media: ImageSource): string {
    return EXTENSIONS[media.mime] ?? 'jpg';
}

export function hasAvif(media: ImageSource): boolean {
    return media.mime.startsWith('image/') && media.mime !== 'image/gif';
}

export function srcset(media: ImageSource, extension: string, max = 1920): string {
    const own = Math.max(1, media.width);
    const entries = WIDTHS.filter((width) => width < own && width <= max).map(
        (width) => `/img/${media.id}/w${width}.${extension} ${width}w`,
    );
    const covering = WIDTHS.find((width) => width >= Math.min(own, max));
    if (covering !== undefined && (own <= max || entries.length === 0)) {
        entries.push(`/img/${media.id}/w${covering}.${extension} ${Math.min(own, covering)}w`);
    }
    return entries.join(', ');
}
