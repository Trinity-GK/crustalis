// Scaffolds a module (an add-on in modules/<name>/, see docs/modules.md) that works from the first
// build: its manifest, the Rust `Module` with an on/off setting, a setting staff edit under Admin →
// Settings, a public page and/or an admin page behind the module's own `<name>.manage` permission
// with its sidebar entry, translations and feature tests. Then installs it with `module:add`.
//
//   npm run make:module -- reviews                      a site page at /reviews and an admin page
//   npm run make:module -- reviews --site               only the site page
//   npm run make:module -- reviews --admin              only the admin page (staff only)
//   npm run make:module -- reviews --description="Customer reviews on product pages."
//   npm run make:module -- reviews --block              also a ```reviews block for page bodies
//
// Flags: --no-add leaves it uninstalled; --dry-run lists what would be written and changes nothing.
// Give it tables with `npm run make:migration -- create_reviews_table --module=reviews`.

import { readdirSync } from 'node:fs';
import { cmsVersion, nameProblem } from './lib/modules.mjs';
import { create, dryRun, fail, parseArgs, pascal, refuseExisting, run, title } from './lib/scaffold.mjs';

const { positional, flags } = parseArgs();
const name = positional[0] ?? '';
const problem = nameProblem(name);
if (problem) {
    fail(
        `${name ? `${problem}.\n` : ''}` +
            'Usage: npm run make:module -- <name> [--site] [--admin] [--block] [--description="…"] [--no-add] [--dry-run]\n' +
            '  <name> is the folder and Rust module name: lowercase letters, digits and _, not a Rust keyword',
    );
}

const block = Boolean(flags.block);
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
            version: '1.0.0',
            cms,
            // A block is a page hook, so the module needs the pages module.
            ...(block ? { requires: ['pages'] } : {}),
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
    'use cms_kernel::config::cms::AppRole;',
    admin &&
        'use cms_kernel::http::middleware::{require_permission, require_staff_two_factor, require_verified_email};',
    admin && 'use cms_kernel::models::Permission;',
    block
        ? 'use cms_kernel::modules::{Extensions, Module, Setting, escape};'
        : 'use cms_kernel::modules::{Module, Setting};',
    block && 'use cms_module_pages::hooks::{Block, Fields, PageHooks};',
    admin && 'use cms_kernel::support::i18n::Bundle;',
].filter((line) => line !== false);

const routes = [
    site &&
        `        if role.serves_site() {
            route.get("/${slug}", site::index);
        }`,
    admin &&
        `        if role.serves_admin() {
            // The same guards as the core's admin pages, plus the module's own permission.
            route
                .prefix("/admin/${slug}")
                .middleware((
                    Authenticate,
                    require_permission(Permission::AdminAccess),
                    require_permission(MANAGE),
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
    `${dir}/Cargo.toml`,
    `[package]
name = "cms-module-${name}"
description = ${JSON.stringify(description)}
version.workspace = true
edition.workspace = true
rust-version.workspace = true
publish.workspace = true
license.workspace = true
# The module's tests run inside the site (tests/modules.rs), where the app with every module exists.
autotests = false

# Bad input gets an error answer, not a panic; an invariant says why with \`expect("…")\`.
[lints.clippy]
unwrap_used = "warn"

[dependencies]
cms-kernel.workspace = true
${block ? 'cms-module-pages = { path = "../pages" }\n' : ''}laravel-rust.workspace = true
serde.workspace = true
serde_json.workspace = true
tokio.workspace = true
tracing.workspace = true
ts-rs.workspace = true
`,
);

create(
    `${dir}/src/lib.rs`,
    `//! ${description}
//! Scaffolded by \`npm run make:module\`; see docs/modules.md. Off with \`${ENV}=false\`, removed with
//! \`npm run module:remove ${name}\`.

${[admin && 'pub mod admin;', site && 'pub mod site;'].filter(Boolean).join('\n')}

${imports.join('\n')}

pub static MODULE: ${Name} = ${Name};

pub struct ${Name};
${
    admin
        ? `
/// Staff need this for the module's admin pages; grant it in Admin → Roles (admins hold it already).
pub const MANAGE: Permission = Permission::Module("${name}.manage");
`
        : ''
}
/// Staff change these under Admin → Settings → ${Title}; read them with \`cms_kernel::modules::settings::of\`.
const SETTINGS: &[Setting] = &[Setting::text("heading", "Heading").default("${Title}")];
${
    block
        ? `
/// A block authors write in page bodies (see \`Module::blocks\`). Its HTML still passes through the
/// page sanitizer, which keeps only the classes listed here; each starts with \`${name}-\`.
const BLOCKS: &[Block] = &[Block {
    kind: "${slug}",
    render: render_block,
    classes: &[("div", &["${name}-block"])],
}];

/// \`\`\`\`markdown
/// \`\`\`${slug}
/// title: Hello
/// text: Written in the page body.
/// \`\`\`
/// \`\`\`\`
fn render_block(source: &str) -> String {
    let fields = Fields::parse(source);
    format!(
        r#"<div class="${name}-block"><h2>{}</h2><p>{}</p></div>"#,
        escape(fields.get("title").unwrap_or_default()),
        escape(fields.get("text").unwrap_or_default())
    )
}
`
        : ''
}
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
${
    block
        ? `
    /// Registers the module's page hooks (its block, below).
    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn PageHooks>(self);
    }
`
        : ''
}
    fn routes(&self, route: &mut Router, role: AppRole) {
${routes}
    }
${
    admin
        ? `
    fn permissions(&self) -> &'static [(Permission, &'static str)] {
        &[(MANAGE, "Manage ${Title.toLowerCase()}")]
    }
`
        : ''
}
    fn settings(&self) -> &'static [Setting] {
        SETTINGS
    }

    // Configuration problems, reported at startup, by \`doctor\` and on Admin → System. An error
    // fails \`doctor\`. For example, with \`Check\` imported from cms_kernel::modules:
    //
    // fn checks(&self, config: &Config) -> Vec<Check> {
    //     match config.section::<${Name}Config>().api_key.is_empty() {
    //         true => vec![Check::error("${name.toUpperCase()}_API_KEY is empty")],
    //         false => Vec::new(),
    //     }
    // }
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
${
    block
        ? `
impl PageHooks for ${Name} {
    fn blocks(&self) -> &'static [Block] {
        BLOCKS
    }
}
`
        : ''
}`,
);

if (site) {
    create(
        `${dir}/src/site.rs`,
        `use laravel::inertia::{self, Page, props};

use cms_kernel::support::seo;

/// The public page at \`/${slug}\`.
pub async fn index() -> laravel::Result<Page> {
    // The title and description search engines see, rendered on the server.
    seo::describe("${Title}", None).await?;
    let settings = cms_kernel::modules::settings::of("${name}".to_owned()).await?;

    Ok(inertia::render("${name}/Index", props! { "heading" => settings.text("heading") }))
}
`,
    );
}

if (admin) {
    create(
        `${dir}/src/admin.rs`,
        `use laravel::inertia::{self, Page, props};

/// The staff page at \`/admin/${slug}\`.
pub async fn index() -> laravel::Result<Page> {
    let settings = cms_kernel::modules::settings::of("${name}".to_owned()).await?;

    Ok(inertia::render("admin/${name}/Index", props! { "heading" => settings.text("heading") }))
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

// Server side: modules/${name}/src/site.rs. The heading is a setting (Admin → Settings → ${Title}).
defineProps<{ heading: string }>();

const { t } = useI18n();
</script>

<template>
    <SiteLayout :title="t('${Title}')">
        <h1 class="text-3xl font-semibold tracking-tight">{{ heading }}</h1>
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

// Server side: modules/${name}/src/admin.rs. The heading is a setting (Admin → Settings → ${Title}).
defineProps<{ heading: string }>();

const { t } = useI18n();
</script>

<template>
    <PageMeta :title="t('${Title}')" />
    <p>{{ heading }}</p>
</template>
`,
    );

    create(
        `${dir}/resources/js/admin/nav.ts`,
        `import type { ModuleNav } from '@/admin/modules';

// Shown while the server serves the module (${ENV}) to staff with its permission. The server still
// checks access on every route.
const nav: ModuleNav = ({ t, props }) =>
    (props.modules.${name} as { enabled?: boolean } | undefined)?.enabled &&
    props.auth.permissions.includes('${name}.manage')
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
    // Strings the server translates: the module's name, its settings and its permission.
    const server = [Title, 'Heading', admin && `Manage ${Title.toLowerCase()}`].filter(Boolean);
    create(
        `${dir}/lang/${locale}/server.json`,
        `${JSON.stringify({ messages: Object.fromEntries(server.map((text) => [text, text])) }, null, 4)}\n`,
    );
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
async fn ${name}_2_the_admin_page_needs_the_modules_permission(app: Application) -> laravel::Result<()> {
    let manager = staff_with(&["admin.access", "${name}.manage"]).await?;
    // Staff, but without \`${name}.manage\` until a role grants it.
    let editor = User::factory().editor().with_two_factor().create().await?;
    let customer = User::factory().create().await?;

    app.get("/admin/${slug}")
        .acting_as(&manager)
        .await
        .assert_inertia()
        .component("admin/${name}/Index");
    app.get("/admin/${slug}").await.assert_redirect_to("/login");
    app.get("/admin/${slug}").acting_as(&editor).await.assert_forbidden();
    app.get("/admin/${slug}").acting_as(&customer).await.assert_forbidden();

    Ok(())
}`,
    `#[laravel::test]
async fn ${name}_4_staff_change_the_heading_in_settings(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;

    app.put("/admin/settings/modules/${name}")
        .acting_as(&admin)
        .json(json!({ "values": { "heading": "Fresh" } }))
        .await
        .assert_redirect();
    app.get("${site ? `/${slug}` : `/admin/${slug}`}")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("heading", "Fresh");

    Ok(())
}`,
    block &&
        `#[laravel::test]
async fn ${name}_5_the_block_renders_sanitized(_app: Application) {
    let html = cms_module_pages::support::markdown::to_safe_html("\`\`\`${slug}\\ntitle: <b>Hi</b>\\n\`\`\`");

    assert!(html.contains(r#"<div class="${name}-block"><h2>&lt;b&gt;Hi&lt;/b&gt;</h2>"#), "{html}");
}`,
    `#[laravel::test]
async fn ${name}_6_the_page_shows_the_saved_heading(app: Application) -> laravel::Result<()> {
    set_module_setting("${name}", "heading", "Stored").await?;
    let admin = User::factory().admin().with_two_factor().create().await?;

    app.get("${site ? `/${slug}` : `/admin/${slug}`}")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("heading", "Stored");

    Ok(())
}`,
    `#[laravel::test(app = ${name}_off)]
async fn ${name}_3_the_module_can_be_switched_off(app: Application) {
${[site && `    app.get("/${slug}").await.assert_not_found();`, admin && `    app.get("/admin/${slug}").await.assert_not_found();`].filter(Boolean).join('\n')}
}

fn ${name}_off() -> Application {
    with_module("${name}", false).create()
}`,
].filter(Boolean);

create(
    `${dir}/tests/mod.rs`,
    `//! The ${Title.toLowerCase()} module (scaffolded by \`npm run make:module\`; extend with your own rules).

use app::models::User;
use app::testing::{${admin ? 'set_module_setting, staff_with, with_module' : 'set_module_setting, with_module'}};
use laravel::testing::prelude::*;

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
  3. Translate the English placeholders in ${dir}/lang/*/.
  4. More settings: add to SETTINGS in ${dir}/src/lib.rs (text, long_text, toggle, number, choice).
  5. cargo test --test modules ${name}`);
