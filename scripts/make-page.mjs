// Scaffolds a page, like `nuxi add page`: the Rust handler, its route, the Vue page and a test.
//
//   npm run make:page -- pricing          public page at /pricing (site service)
//   npm run make:page -- admin/reports    admin page at /admin/reports (staff only)
//
// Then fill in the handler's props and the Vue page, add the title's translation to
// resources/lang/<locale>/<site|admin>.json, and run `npm run routes:generate`.

import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';

const input = process.argv[2] ?? '';
const match = /^(admin\/)?([a-z][a-z0-9-]*)$/.exec(input);
if (!match) {
    console.error('Usage: npm run make:page -- <name> | admin/<name>   (lowercase letters, numbers and dashes)');
    process.exit(1);
}

const admin = Boolean(match[1]);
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

for (const path of Object.values(files)) {
    if (existsSync(path)) {
        console.error(`${path} already exists; nothing was changed.`);
        process.exit(1);
    }
}

const routes = 'src/routes/web.rs';
const marker = admin
    ? '// `npm run make:page -- admin/…` adds admin pages above this line.'
    : '// `npm run make:page` adds public pages above this line.';
const routesSource = readFileSync(routes, 'utf8');
if (!routesSource.includes(marker)) {
    console.error(`Couldn't find the make:page marker in ${routes}; add the route by hand.`);
    process.exit(1);
}

function write(path, contents) {
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, contents);
    console.log(`created  ${path}`);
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

// Register the module, keeping the list sorted.
const modules = admin ? 'src/http/handlers/admin/mod.rs' : 'src/http/handlers/mod.rs';
const lines = readFileSync(modules, 'utf8').split('\n');
const declarations = lines.filter((line) => line.startsWith('pub mod '));
const others = lines.filter((line) => !line.startsWith('pub mod ') && line.trim() !== '');
const moduleName = (line) => line.slice('pub mod '.length, -1);
// Byte order of the names, which is what rustfmt keeps (`api` before `api_tokens`).
const sorted = [...declarations, `pub mod ${snake};`].sort((a, b) =>
    moduleName(a) < moduleName(b) ? -1 : moduleName(a) > moduleName(b) ? 1 : 0,
);
writeFileSync(modules, [...others, ...sorted].join('\n') + '\n');
console.log(`updated  ${modules}`);

const handlerPath = admin ? `admin::${snake}::show` : `crate::http::handlers::${snake}::show`;
const indent = admin ? '            ' : '    ';
const routePath = admin ? `/${slug}` : url;
const route = `${indent}route.get("${routePath}", ${handlerPath});\n\n${indent}${marker}`;
writeFileSync(routes, routesSource.replace(`${indent}${marker}`, route));
console.log(`updated  ${routes}  (GET ${url})`);

console.log(`
Next:
  1. Fill in the props in ${files.handler} and the page in ${files.page}.
  2. Translate "${title}" in resources/lang/*/${app}.json (npm run translations:check lists what's missing).
  3. npm run routes:generate, then cargo test ${testName}`);
