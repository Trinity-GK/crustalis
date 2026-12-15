// Starting points for a new site: `npm run setup` asks for one, and `npm run module:preset <name>`
// switches an existing site to one. A preset only picks modules; each still brings what it requires
// (module.json `requires`), and modules can be added or removed afterwards.

/** @type {Record<string, { description: string, modules: string[] }>} */
export const PRESETS = {
    minimal: {
        description:
            'The kernel alone: people sign in with a password and an authenticator app, with no admin panel, account screens, pages, media library or other modules. Build on it with your own code, or add modules later.',
        modules: [],
    },
    blog: {
        description:
            'A blog: the admin panel, the account screens, pages and posts, the media library, passkeys, menus, search, consent for third-party scripts, comments that members can report, public member profiles, guest posts members send for review, notices to staff and members by email and in the admin, feeds, a sitemap, content checks, scheduling, preview links, analytics, redirects, address rules, rate limits, a page cache and importing from WordPress.',
        modules: [
            'admin',
            'accounts',
            'media',
            'pages',
            'menus',
            'search',
            'consent',
            'fonts',
            'image_providers',
            'passkeys',
            'magic_links',
            'social_login',
            'og_images',
            'comments',
            'reports',
            'profiles',
            'submissions',
            'notifications',
            'feeds',
            'seo',
            'sitemap',
            'content_checks',
            'calendar',
            'previews',
            'analytics',
            'link_checker',
            'redirects',
            'routes',
            'rate_limits',
            'import',
            'csp_reports',
            'response_cache',
        ],
    },
    site: {
        description:
            'A company or marketing site: the admin panel, the account screens, pages, the media library, passkeys, menus, search, consent for third-party scripts, forms, email templates, a newsletter, a sitemap, content checks, preview links, analytics, redirects, address rules, rate limits and a page cache.',
        modules: [
            'admin',
            'accounts',
            'media',
            'pages',
            'menus',
            'search',
            'consent',
            'fonts',
            'image_providers',
            'passkeys',
            'magic_links',
            'social_login',
            'og_images',
            'forms',
            'email',
            'newsletter',
            'feeds',
            'seo',
            'sitemap',
            'content_checks',
            'calendar',
            'previews',
            'analytics',
            'link_checker',
            'redirects',
            'routes',
            'rate_limits',
            'csp_reports',
            'response_cache',
        ],
    },
    headless: {
        description:
            'Content for your own frontend: pages and posts, the media library and the read-only JSON API, with no admin panel. Write content from code, or bring your own admin (docs/custom-admin.md).',
        modules: ['pages', 'media', 'api'],
    },
    everything: {
        description:
            'Every module in modules/, the example pages included (they stay off until EXAMPLES_ENABLED=true).',
        modules: ['*'],
    },
};
