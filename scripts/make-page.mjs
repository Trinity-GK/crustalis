// Scaffolds a page, like `nuxi add page`: the Rust handler, its route, the Vue page and a test.
//
//   npm run make:page -- pricing          public page at /pricing (site service)
//   npm run make:page -- admin/reports    admin page at /admin/reports (staff only)
//
// Then fill in the handler's props and the Vue page, add the title's translation to
// resources/lang/<locale>/<site|admin>.json, and run `npm run routes:generate`. --dry-run lists
// the files without writing them.

import { readdirSync } from 'node:fs';
import { listed } from './lib/modules.mjs';
import { addSortedModule, create as write, dryRun, parseArgs, read, refuseExisting, update } from './lib/scaffold.mjs';

const input = parseArgs().positional[0] ?? '';
const match = /^(admin\/)?([a-z][a-z0-9-]*)$/.exec(input);
if (!match) {
    console.error(
        'Usage: npm run make:page -- <name> | admin/<name> [--dry-run]   (lowercase letters, numbers and dashes)',
    );
    process.exit(1);
}

const admin = Boolean(match[1]);
if (admin && !listed(process.cwd()).includes('admin')) {
    console.error('Admin pages need the admin panel: npm run module:add admin');
    process.exit(1);
}
const slug = match[2];
const snake = slug.replaceAll('-', '_');
const pascal = slug
    .split('-')
    .map((word) => word[0].toUpperCase() + word.slice(1))
    .join('');
const title = slug
    .split('-')
    .map((word, index) => (index === 0 ? word[0].toUpperCase() + word.slice(1) : word))
    .join(' ');

const app = admin ? 'admin' : 'site';
const component = admin ? `admin/${pascal}` : pascal;
const url = admin ? `/admin/${slug}` : `/${slug}`;

const files = {
    handler: admin ? `src/http/handlers/admin/${snake}.rs` : `src/http/handlers/${snake}.rs`,
    page: `resources/js/${app}/pages/${component}.vue`,
    test: `tests/${admin ? 'admin_' : ''}${snake}_page.rs`,
};

refuseExisting(Object.values(files));

const routes = 'src/routes/web.rs';
const marker = admin
    ? '// `npm run make:page -- admin/…` adds admin pages above this line.'
    : '// `npm run make:page` adds public pages above this line.';
const routesSource = read(routes);
if (!routesSource.includes(marker)) {
    console.error(`Couldn't find the make:page marker in ${routes}; add the route by hand.`);
    process.exit(1);
}

write(
    files.handler,
    admin
        ? `use laravel::inertia::{self, Page, props};

/// The ${title.toLowerCase()} page at \`${url}\`.
pub async fn show() -> Page {
    inertia::render("${component}", props! {})
}
`
        : `use laravel::inertia::{self, Page, props};

use crate::support::seo;

/// The ${title.toLowerCase()} page at \`${url}\`.
pub async fn show() -> laravel::Result<Page> {
    // The title and description search engines see, rendered on the server.
    seo::describe("${title}", None).await?;

    Ok(inertia::render("${component}", props! {}))
}
`,
);

// Admin pages get the persistent layout automatically (admin/app.ts) and set the header with
// <PageMeta>; site pages wrap themselves in <SiteLayout>, which also renders their SEO tags.
write(
    files.page,
    admin
        ? `<script setup lang="ts">
import PageMeta from '@/admin/components/PageMeta.vue';
import { useI18n } from '@/shared/i18n';

const { t } = useI18n();
</script>

<template>
    <PageMeta :title="t('${title}')" />
    <p>{{ t('${title}') }}</p>
</template>
`
        : `<script setup lang="ts">
import SiteLayout from '@/site/layouts/SiteLayout.vue';
import { useI18n } from '@/shared/i18n';

const { t } = useI18n();
</script>

<template>
    <SiteLayout :title="t('${title}')">
        <p>{{ t('${title}') }}</p>
    </SiteLayout>
</template>
`,
);

const testName = `${admin ? 'admin_' : ''}${snake}_page_renders`;
write(
    files.test,
    admin
        ? `use app::models::User;
use laravel::testing::prelude::*;

#[laravel::test]
async fn ${testName}(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;

    let page = app.get("${url}").acting_as(&admin).await;
    page.assert_ok();
    assert!(page.text().contains(r#""component":"${component.replace('/', '\\/')}""#));

    app.get("${url}").await.assert_redirect_to("/login");

    Ok(())
}
`
        : `use laravel::testing::prelude::*;

#[laravel::test]
async fn ${testName}(app: Application) {
    let page = app.get("${url}").await;
    page.assert_ok();
    assert!(page.text().contains(r#""component":"${component}""#));
}
`,
);

addSortedModule(admin ? 'src/http/handlers/admin/mod.rs' : 'src/http/handlers/mod.rs', `pub mod ${snake};`);

const handlerPath = admin ? `crate::http::handlers::admin::${snake}::show` : `crate::http::handlers::${snake}::show`;
const indent = admin ? '            ' : '    ';
const routePath = admin ? `/${slug}` : url;
const route = `${indent}route.get("${routePath}", ${handlerPath});\n\n${indent}${marker}`;
update(routes, routesSource.replace(`${indent}${marker}`, route), `GET ${url}`);

// The title starts in English in every other locale so the checks pass; translate it.
for (const locale of readdirSync('resources/lang').filter((code) => code !== 'en')) {
    const path = `resources/lang/${locale}/${app}.json`;
    const catalog = JSON.parse(read(path));
    if (!(title in catalog))
        update(
            path,
            `${JSON.stringify({ ...catalog, [title]: title }, null, 4)}
`,
            `"${title}" to translate`,
        );
}

console.log(`
${dryRun ? 'Dry run: nothing was written.\n' : ''}Next:
  1. Fill in the props in ${files.handler} and the page in ${files.page}.
  2. Translate "${title}" in resources/lang/*/${app}.json.
  3. npm run routes:generate, then cargo test ${testName}`);
