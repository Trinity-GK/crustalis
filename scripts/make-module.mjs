// Scaffolds a module (an add-on in modules/<name>/, see docs/modules.md) that works from the first
// build: its manifest, the Rust `Module` with an on/off setting, a public page and/or an admin page
// with its sidebar entry, translations and feature tests. Then installs it with `module:add`.
//
//   npm run make:module -- reviews                      a site page at /reviews and an admin page
//   npm run make:module -- reviews --site               only the site page
//   npm run make:module -- reviews --admin              only the admin page (staff only)
//   npm run make:module -- reviews --description="Customer reviews on product pages."
//
// Flags: --no-add leaves it uninstalled; --dry-run lists what would be written and changes nothing.
// Give it tables with `npm run make:migration -- create_reviews_table --module=reviews`.

import { readdirSync } from 'node:fs';
import { cmsVersion } from './lib/modules.mjs';
import { create, dryRun, fail, parseArgs, pascal, refuseExisting, run, title } from './lib/scaffold.mjs';

const { positional, flags } = parseArgs();
const name = positional[0] ?? '';
if (!/^[a-z][a-z0-9_]*$/.test(name)) {
    fail(
        'Usage: npm run make:module -- <name> [--site] [--admin] [--description="…"] [--no-add] [--dry-run]\n' +
            '  <name> is the folder and Rust module name: lowercase letters, digits and _',
    );
}

const site = Boolean(flags.site) || !flags.admin;
const admin = Boolean(flags.admin) || !flags.site;
const dir = `modules/${name}`;
const Name = pascal(name);
const Title = title(name);
const slug = name.replaceAll('_', '-');
const ENV = `${name.toUpperCase()}_ENABLED`;
const description =
    typeof flags.description === 'string' ? flags.description : `${Title}: describe what this module adds.`;

refuseExisting([dir]);

const [major, minor] = cmsVersion(process.cwd()).split('.').map(Number);
const cms = major === 0 ? `>=0.${minor}.0, <0.${minor + 1}.0` : `>=${major}.${minor}.0, <${major + 1}.0.0`;

create(
    `${dir}/module.json`,
    `${JSON.stringify(
        {
            name,
            description,
            version: '0.1.0',
            cms,
            bundles: [site && 'site', admin && 'admin'].filter(Boolean),
            env: {
                [ENV]: { default: 'true', description: `Serve the ${Title.toLowerCase()} module's pages.` },
            },
            tables: [],
        },
        null,
        4,
    )}\n`,
);

// --- Rust ----------------------------------------------------------------------------------------

const imports = [
    admin && 'use laravel::auth::Authenticate;',
    'use laravel::config::{Config, Section};',
    'use laravel::prelude::*;',
    admin && 'use serde_json::json;',
    '',
    'use crate::config::cms::AppRole;',
    admin && 'use crate::http::middleware::{require_permission, require_staff_two_factor, require_verified_email};',
    admin && 'use crate::models::Permission;',
    'use crate::modules::Module;',
    admin && 'use crate::support::i18n::Bundle;',
].filter((line) => line !== false);

const routes = [
    site &&
        `        if role.serves_site() {
            route.get("/${slug}", site::index);
        }`,
    admin &&
        `        if role.serves_admin() {
            // The same guards as the core's admin pages.
            route
                .prefix("/admin/${slug}")
                .middleware((
                    Authenticate,
                    require_permission(Permission::AdminAccess),
                    require_verified_email,
                    require_staff_two_factor,
                ))
                .group(|route| {
                    route.get("/", admin::index);

                    // \`npm run make:resource -- … --module=${name}\` adds admin routes above this line.
                });
        }`,
]
    .filter(Boolean)
    .join('\n');

create(
    `${dir}/src/lib.rs`,
    `//! ${description}
//! Scaffolded by \`npm run make:module\`; see docs/modules.md. Off with \`${ENV}=false\`, removed with
//! \`npm run module:remove ${name}\`.

${[admin && 'pub mod admin;', site && 'pub mod site;'].filter(Boolean).join('\n')}

${imports.join('\n')}

pub static MODULE: ${Name} = ${Name};

pub struct ${Name};

#[derive(Debug, Clone, Section)]
pub struct ${Name}Config {
    /// Whether the module's pages are served.
    #[env("${ENV}", default = true)]
    pub enabled: bool,
}

impl Module for ${Name} {
    fn name(&self) -> &'static str {
        "${name}"
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<${Name}Config>().enabled
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
${routes}
    }
${
    admin
        ? `
    /// Tells the admin sidebar (resources/js/admin/nav.ts) whether to show the module's entry.
    fn props(&self, bundle: Bundle) -> Option<serde_json::Value> {
        match bundle {
            Bundle::Admin => Some(json!({ "enabled": laravel::config().section::<${Name}Config>().enabled })),
            Bundle::Site => None,
        }
    }
`
        : ''
}}
`,
);

if (site) {
    create(
        `${dir}/src/site.rs`,
        `use laravel::inertia::{self, Page, props};

use crate::support::seo;

/// The public page at \`/${slug}\`.
pub async fn index() -> laravel::Result<Page> {
    // The title and description search engines see, rendered on the server.
    seo::describe("${Title}", None).await?;

    Ok(inertia::render("${name}/Index", props! {}))
}
`,
    );
}

if (admin) {
    create(
        `${dir}/src/admin.rs`,
        `use laravel::inertia::{self, Page, props};

/// The staff page at \`/admin/${slug}\`.
pub async fn index() -> Page {
    inertia::render("admin/${name}/Index", props! {})
}
`,
    );
}

// --- Frontend ------------------------------------------------------------------------------------

if (site) {
    create(
        `${dir}/resources/js/site/pages/${name}/Index.vue`,
        `<script setup lang="ts">
import SiteLayout from '@/site/layouts/SiteLayout.vue';
import { useI18n } from '@/shared/i18n';

// Server side: modules/${name}/src/site.rs.
const { t } = useI18n();
</script>

<template>
    <SiteLayout :title="t('${Title}')">
        <p>{{ t('${Title}') }}</p>
    </SiteLayout>
</template>
`,
    );
}

if (admin) {
    create(
        `${dir}/resources/js/admin/pages/admin/${name}/Index.vue`,
        `<script setup lang="ts">
import PageMeta from '@/admin/components/PageMeta.vue';
import { useI18n } from '@/shared/i18n';

// Server side: modules/${name}/src/admin.rs.
const { t } = useI18n();
</script>

<template>
    <PageMeta :title="t('${Title}')" />
    <p>{{ t('${Title}') }}</p>
</template>
`,
    );

    create(
        `${dir}/resources/js/admin/nav.ts`,
        `import type { ModuleNav } from '@/admin/modules';

// Shown while the server serves the module (${ENV}). The server still checks access on every route.
const nav: ModuleNav = ({ t, props }) =>
    (props.modules.${name} as { enabled?: boolean } | undefined)?.enabled
        ? [{ label: t('${Title}'), icon: 'i-lucide-puzzle', to: '/admin/${slug}' }]
        : [];

export default nav;
`,
    );
}

// English is the source text; other locales start with it so the checks pass. Translate them.
for (const locale of readdirSync('resources/lang').filter((code) => code !== 'en')) {
    for (const bundle of [site && 'site', admin && 'admin'].filter(Boolean)) {
        create(`${dir}/lang/${locale}/${bundle}.json`, `${JSON.stringify({ [Title]: Title }, null, 4)}\n`);
    }
}

// --- Tests ---------------------------------------------------------------------------------------

const tests = [
    site &&
        `#[laravel::test]
async fn ${name}_1_the_site_page_renders(app: Application) {
    app.get("/${slug}").await.assert_inertia().component("${name}/Index");
}`,
    admin &&
        `#[laravel::test]
async fn ${name}_2_the_admin_page_is_for_staff(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;
    let customer = User::factory().create().await?;

    app.get("/admin/${slug}")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("admin/${name}/Index");
    app.get("/admin/${slug}").await.assert_redirect_to("/login");
    app.get("/admin/${slug}").acting_as(&customer).await.assert_forbidden();

    Ok(())
}`,
    `#[laravel::test(app = ${name}_off)]
async fn ${name}_3_the_module_can_be_switched_off(app: Application) {
${[site && `    app.get("/${slug}").await.assert_not_found();`, admin && `    app.get("/admin/${slug}").await.assert_not_found();`].filter(Boolean).join('\n')}
}

fn ${name}_off() -> Application {
    app::testing::configure().with_env("${ENV}", "false").create()
}`,
].filter(Boolean);

create(
    `${dir}/tests/mod.rs`,
    `//! The ${Title.toLowerCase()} module (scaffolded by \`npm run make:module\`; extend with your own rules).

${admin ? 'use app::models::User;\n' : ''}use laravel::testing::prelude::*;

${tests.join('\n\n')}
`,
);

// --- Install -------------------------------------------------------------------------------------

if (flags['no-add']) {
    console.log(`\nNot installed. Install it with: npm run module:add ${name}`);
} else {
    run(process.execPath, ['scripts/modules.mjs', 'add', name]);
}
run('rustfmt', ['--edition', '2024', `${dir}/src/lib.rs`, `${dir}/tests/mod.rs`]);
run('npm', ['run', '-s', 'check:fix']);

console.log(`
${dryRun ? 'Dry run: nothing was written.\n' : ''}Next:
  1. Build the feature in ${dir}/src (handlers) and ${dir}/resources/js (pages).
  2. Tables: npm run make:migration -- create_${name}_table --module=${name}, then list them in module.json "tables".
  3. Translate "${Title}" in ${dir}/lang/*/.
  4. cargo test --test modules ${name}`);
