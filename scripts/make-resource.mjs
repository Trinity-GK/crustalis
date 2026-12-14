// Scaffolds a full admin resource, like `cargo loco generate scaffold` or Rails' scaffold: a
// migration, a model with its factory, CRUD handlers and routes in the admin, the Nuxt UI list and
// form pages, translation keys and a feature test.
//
//   npm run make:resource -- projects title:string body:text? done:bool budget:int?
//   npm run make:model -- projects title:string done:bool      only the migration, model and factory
//   npm run make:resource -- reviews body:text --module=shop   inside modules/shop instead of the core
//
// Field types: string (up to 255 characters), text, bool, int. A trailing `?` makes a field
// optional (not for bool). The name is the plural table name; the model is its singular.
// Afterwards: `cargo run -- migrate`, translate the new keys, and add the screen to the admin
// sidebar (the module's resources/js/admin/nav.ts, or the site's own resources/js/admin/nav.ts) if
// it should have one. --dry-run lists the
// files without writing them; --no-generate skips formatting and the generated types and routes.

import { existsSync, readFileSync, readdirSync } from 'node:fs';
import {
    addSortedModule,
    create as write,
    dryRun,
    fail,
    migrationFiles,
    migrationStamp,
    parseArgs,
    refuseExisting,
    run,
    update,
    withModDeclaration,
} from './lib/scaffold.mjs';

const { positional, flags } = parseArgs();
const [name, ...fieldArgs] = positional;
const skipGenerate = Boolean(flags['no-generate']);
const modelOnly = Boolean(flags['model-only']);
const module = typeof flags.module === 'string' ? flags.module : null;
const command = modelOnly ? 'make:model' : 'make:resource';

if (!name || !/^[a-z][a-z0-9_]*s$/.test(name) || fieldArgs.length === 0) {
    console.error(
        `Usage: npm run ${command} -- <plural_name> field:type[?] ... [--module=<name>] [--dry-run] [--no-generate]`,
    );
    console.error(`  e.g. npm run ${command} -- projects title:string body:text? done:bool`);
    console.error('  types: string, text, bool, int; ? makes a field optional');
    process.exit(1);
}

const TYPES = {
    string: {
        rust: 'String',
        column: (c) => `table.string("${c}");`,
        fake: 'fake.words(3)',
        rule: 'max_length(255)',
        ts: 'string',
    },
    text: {
        rust: 'String',
        column: (c) => `table.text("${c}");`,
        fake: 'fake.paragraph()',
        rule: 'max_length(100000)',
        ts: 'string',
    },
    bool: {
        rust: 'bool',
        column: (c) => `table.boolean("${c}").default(false);`,
        fake: 'fake.boolean(50)',
        rule: null,
        ts: 'boolean',
    },
    int: {
        rust: 'i64',
        column: (c) => `table.big_integer("${c}");`,
        fake: 'fake.number(1..=100)',
        rule: null,
        ts: 'number',
    },
};

const fields = fieldArgs.map((arg) => {
    const match = /^([a-z][a-z0-9_]*):(string|text|bool|int)(\?)?$/.exec(arg);
    if (!match) {
        console.error(`Couldn't read the field "${arg}": write name:type, like title:string or body:text?`);
        process.exit(1);
    }
    const [, field, type, optional] = match;
    if (type === 'bool' && optional) {
        console.error(`"${arg}": a bool can't be optional (it defaults to false).`);
        process.exit(1);
    }
    if (['id', 'created_at', 'updated_at'].includes(field)) {
        console.error(`"${field}" is added for you.`);
        process.exit(1);
    }
    return { name: field, type, optional: Boolean(optional), ...TYPES[type] };
});

const table = name;
const singular = name.endsWith('ies') ? `${name.slice(0, -3)}y` : name.replace(/s$/, '');
const pascal = (text) =>
    text
        .split('_')
        .map((word) => word[0].toUpperCase() + word.slice(1))
        .join('');
const Model = pascal(singular);
const Plural = pascal(table);
const words = (text) => text.replaceAll('_', ' ');
const Title = (text) => words(text)[0].toUpperCase() + words(text).slice(1);
const label = fields[0];

const stamp = migrationStamp();

// In a module, everything goes in modules/<name>/: the admin pages at /admin/<module>/<table>, behind
// the module's own admin guards, and the model at app::modules::<module>::models.
const root = module ? `modules/${module}/` : '';
if (module && !existsSync(`${root}module.json`)) {
    fail(`modules/${module} isn't a module (create one with npm run make:module -- ${module}).`);
}
const adminUrl = module ? `/admin/${module.replaceAll('_', '-')}/${table}` : `/admin/${table}`;
const routeName = module ? `${module}.admin.${table}` : `admin.${table}`;
const component = module ? `admin/${module}/${table}` : `admin/${table}`;
const modelModule = module ? `modules::${module}::models` : 'models';
// Inside a module crate the kernel is `cms_kernel` and the module itself is `crate`.
const kernel = module ? 'cms_kernel' : 'crate';
const ownModels = module ? 'models' : modelModule;

const files = {
    migration: `${root}database/migrations/${stamp}_create_${table}_table.rs`,
    model: `${root}src/models/${singular}.rs`,
    ...(modelOnly
        ? {}
        : {
              handler: module ? `${root}src/admin/${table}.rs` : `src/http/handlers/admin/${table}.rs`,
              index: `${root}resources/js/admin/pages/${component}/Index.vue`,
              form: `${root}resources/js/admin/pages/${component}/Form.vue`,
          }),
    test: `${root}tests/${table}.rs`,
};

refuseExisting(Object.values(files));
if (migrationFiles().some((file) => file.endsWith(`_create_${table}_table.rs`))) {
    fail(`A migration creating ${table} already exists; nothing was changed.`);
}
// Model types share one TypeScript folder, the core's and every module's.
if (existsSync(`resources/js/shared/generated/${Model}.ts`)) {
    fail(`A type named ${Model} already exists in resources/js/shared/generated; choose another name.`);
}

const routes = module ? `${root}src/lib.rs` : 'src/routes/web.rs';
const markerText = module ? 'adds admin routes above this line.' : 'adds admin pages above this line.';
let routesSource = readFileSync(routes, 'utf8');
const marker = routesSource.split(/\r?\n/).find((line) => line.trim().startsWith('//') && line.includes(markerText));
if (!modelOnly && !marker) {
    fail(
        module
            ? `${routes} has no admin route marker. Modules made by make:module have one in their admin group:\n` +
                  `    // \`npm run make:resource -- … --module=${module}\` adds admin routes above this line.`
            : `Couldn't find the admin route marker in ${routes}.`,
    );
}
const adminParent = existsSync(`${root}src/admin/mod.rs`) ? `${root}src/admin/mod.rs` : `${root}src/admin.rs`;
if (!modelOnly && module && !existsSync(adminParent)) fail(`modules/${module} has no admin (src/admin.rs).`);

// --- Migration -------------------------------------------------------------------------------------

write(
    files.migration,
    `use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("${table}", |table| {
            table.id();
${fields.map((f) => `            ${f.column(f.name).replace(/;$/, f.optional ? '.nullable();' : ';')}`).join('\n')}
            table.timestamps();
        })
        .await
}
`,
);

// --- Model -------------------------------------------------------------------------------------

const rustType = (f) => (f.optional ? `Option<${f.rust}>` : f.rust);
write(
    files.model,
    `use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use ts_rs::TS;

#[model]
#[derive(TS)]
#[ts(export)]
pub struct ${Model} {
    pub id: u64,
${fields.map((f) => `${f.type === 'bool' ? '    #[default]\n' : ''}    pub ${f.name}: ${rustType(f)},`).join('\n')}
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

#[factory(${Model})]
pub struct ${Model}Factory;

impl ${Model}Factory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<${Model}> {
        create!(${Model} {
${fields.map((f) => `            ${f.name}: ${f.fake},`).join('\n')}
        })
    }
}
`,
);

const strings = new Set([Title(table), `New ${words(singular)}`, `Edit ${words(singular)}`, 'Save', 'Edit']);

if (!modelOnly) {
    // --- Handlers ----------------------------------------------------------------------------------

    const inputFields = fields
        .map((f) => {
            const rules = [!f.optional && f.type !== 'bool' ? 'required' : null, f.rule].filter(Boolean);
            const attributes = [
                f.type === 'bool' ? '    #[serde(default)]' : null,
                rules.length ? `    #[validate(${rules.join(', ')})]` : null,
            ].filter(Boolean);
            return [...attributes, `    ${f.name}: ${rustType(f)},`].join('\n');
        })
        .join('\n');

    write(
        files.handler,
        `//! ${Plural} in the admin panel (\`npm run make:resource\`). Every staff member with admin access
//! can manage them; for a dedicated permission, add one to \`Permission\` and wrap the routes in
//! \`require_permission(...)\`.

use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;

use ${kernel}::http::precognition::Form;
use crate::${ownModels}::${Model};

#[laravel::input(fills = ${Model})]
#[validate(authenticated)]
pub struct ${Model}Input {
${inputFields}
}

pub async fn index() -> laravel::Result<Page> {
    let ${table} = ${Model}::query()
        .order_by(${Model}::id.desc())
        .paginate(20)
        .await?
        .with_query_string();

    Ok(inertia::render("${component}/Index", props! { ${table} }))
}

pub async fn create() -> Page {
    inertia::render("${component}/Form", props! { "${singular}" => None::<${Model}> })
}

pub async fn store(Form(input): Form<${Model}Input>) -> laravel::Result<Redirect> {
    create!(${Model} { ..input }).await?;
    inertia::flash("toast", "${Title(singular)} created.")?;

    Ok(redirect!(index))
}

pub async fn edit(${singular}: ${Model}) -> Page {
    inertia::render("${component}/Form", props! { "${singular}" => Some(${singular}) })
}

pub async fn update(mut ${singular}: ${Model}, Form(input): Form<${Model}Input>) -> laravel::Result<Redirect> {
    update!(${singular} { ..input }).await?;
    inertia::flash("toast", "${Title(singular)} saved.")?;

    Ok(redirect!(index))
}

pub async fn destroy(${singular}: ${Model}) -> laravel::Result<Redirect> {
    ${singular}.delete().await?;
    inertia::flash("toast", "${Title(singular)} deleted.")?;

    Ok(redirect!(index))
}
`,
    );

    // --- Vue pages ---------------------------------------------------------------------------------

    fields.forEach((f) => strings.add(Title(f.name)));
    strings.add(`Delete this ${words(singular)}?`);
    strings.add(`No ${words(table)} yet.`);

    // Yes/no fields show a check mark rather than "true"/"false".
    const boolCells = fields
        .filter((f) => f.type === 'bool')
        .map(
            (f) =>
                `        <template #${f.name}-cell="{ row }">\n            <UIcon v-if="row.original.${f.name}" name="i-lucide-check" class="size-4 text-success" />\n        </template>\n`,
        )
        .join('');

    const columns = fields
        .filter((f) => f.type !== 'text')
        .map((f) => `    { accessorKey: '${f.name}', header: t('${Title(f.name)}') },`)
        .join('\n');

    write(
        files.index,
        `<script setup lang="ts">
import type { TableColumn } from '@nuxt/ui';
import { computed } from 'vue';
import ConfirmDelete from '@/admin/components/ConfirmDelete.vue';
import PageActions from '@/admin/components/PageActions.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { ${Model} } from '@/shared/types';

defineProps<{ ${table}: { data: ${Model}[] } }>();

const { t } = useI18n();

const columns = computed<TableColumn<${Model}>[]>(() => [
${columns}
    { id: 'actions', header: '', meta: { class: { td: 'text-right' } } },
]);
</script>

<template>
    <PageMeta :title="t('${Title(table)}')" />
    <PageActions>
        <UButton :label="t('New ${words(singular)}')" icon="i-lucide-plus" :to="route('${routeName}.create')" />
    </PageActions>

    <UTable :data="${table}.data" :columns="columns" class="rounded-lg border border-default">
        <template #empty>{{ t('No ${words(table)} yet.') }}</template>
${boolCells}        <template #actions-cell="{ row }">
            <div class="flex justify-end gap-1">
                <UButton
                    icon="i-lucide-pencil"
                    color="neutral"
                    variant="ghost"
                    size="sm"
                    :aria-label="t('Edit')"
                    :to="route('${routeName}.edit', { ${singular}: row.original.id })"
                />
                <ConfirmDelete
                    :url="route('${routeName}.destroy', { ${singular}: row.original.id })"
                    :title="t('Delete this ${words(singular)}?')"
                    :description="String(row.original.${label.name} ?? '')"
                />
            </div>
        </template>
    </UTable>
</template>
`,
    );

    const formDefaults = fields
        .map((f) => {
            const fallback = f.type === 'bool' ? 'false' : f.type === 'int' ? 'null as number | null' : "''";
            return `    ${f.name}: props.${singular}?.${f.name} ?? ${fallback},`;
        })
        .join('\n');

    const formFields = fields
        .map((f) => {
            const attrs = `name="${f.name}"${!f.optional && f.type !== 'bool' ? ' required' : ''} :error="form.errors.${f.name}"`;
            const blur = `@blur="form.validate('${f.name}')"`;
            const control = {
                string: `<UInput v-model="form.${f.name}" class="w-full" maxlength="255" ${blur} />`,
                text: `<UTextarea v-model="form.${f.name}" class="w-full" :rows="6" ${blur} />`,
                int: `<UInput v-model.number="form.${f.name}" type="number" class="w-48" ${blur} />`,
                bool: `<UCheckbox v-model="form.${f.name}" :label="t('${Title(f.name)}')" />`,
            }[f.type];
            const fieldLabel = f.type === 'bool' ? '' : ` :label="t('${Title(f.name)}')"`;
            return `        <UFormField${fieldLabel} ${attrs}>\n            ${control}\n        </UFormField>`;
        })
        .join('\n');

    write(
        files.form,
        `<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { ${Model} } from '@/shared/types';

const props = defineProps<{ ${singular}: ${Model} | null }>();

const { t } = useI18n();

// Precognition: each field is checked against the Rust rules (${Model}Input) as it loses focus.
const form = useForm(
    props.${singular} ? 'put' : 'post',
    props.${singular} ? route('${routeName}.update', { ${singular}: props.${singular}.id }) : route('${routeName}.store'),
    {
${formDefaults.replaceAll('\n    ', '\n        ').replace(/^ {4}/, '        ')}
    },
);
</script>

<template>
    <PageMeta :title="${singular} ? t('Edit ${words(singular)}') : t('New ${words(singular)}')" />
    <form class="max-w-xl space-y-5" novalidate @submit.prevent="form.submit()">
${formFields}
        <UButton type="submit" :label="t('Save')" :loading="form.processing" />
    </form>
</template>
`,
    );
}

// --- Test --------------------------------------------------------------------------------------

const sample = (f, n) =>
    ({ string: `"${Title(f.name)} ${n}"`, text: `"Some ${words(f.name)}."`, bool: 'true', int: `${n}` })[f.type];
if (modelOnly) {
    write(
        files.test,
        `//! ${Plural} (scaffolded by \`npm run make:model\`; extend with your own rules).

use app::${modelModule}::${Model};
use laravel::testing::prelude::*;

#[laravel::test]
async fn ${table}_can_be_made_by_their_factory(_app: Application) -> laravel::Result<()> {
    let ${singular} = ${Model}::factory().create().await?;

    assert_eq!(${Model}::find_or_fail(${singular}.id).await?.${label.name}, ${singular}.${label.name});

    Ok(())
}
`,
    );
} else {
    write(
        files.test,
        `//! ${Plural} in the admin (scaffolded by \`npm run make:resource\`; extend with your own rules).

${module ? `use app::models::User;\nuse app::${modelModule}::${Model};` : `use app::models::{${Model}, User};`}
use app::testing::staff_with;
use laravel::testing::prelude::*;

#[laravel::test]
async fn ${table}_can_be_created_edited_and_deleted(app: Application) -> laravel::Result<()> {
    // ${module ? `Staff holding the module's permission manage them.` : 'Any staff member with admin access manages them.'}
    let admin = staff_with(&[${module ? `"admin.access", "${module}.manage"` : '"admin.access"'}]).await?;

    app.get("${adminUrl}").acting_as(&admin).await.assert_ok();
    app.post("${adminUrl}")
        .acting_as(&admin)
        .json(json!({ ${fields.map((f) => `"${f.name}": ${sample(f, 1)}`).join(', ')} }))
        .await
        .assert_redirect();

    let ${singular} = ${Model}::query().first().await?.expect("it was created");
    app.put(format!("${adminUrl}/{}", ${singular}.id))
        .acting_as(&admin)
        .json(json!({ ${fields.map((f) => `"${f.name}": ${sample(f, 2)}`).join(', ')} }))
        .await
        .assert_redirect();
    assert_eq!(${Model}::find_or_fail(${singular}.id).await?.${label.name}, ${label.optional ? 'Some(' : ''}${sample(label, 2)}${label.type === 'string' || label.type === 'text' ? '.to_owned()' : ''}${label.optional ? ')' : ''});

    app.delete(format!("${adminUrl}/{}", ${singular}.id)).acting_as(&admin).await.assert_redirect();
    assert_eq!(${Model}::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn ${table}_are_for_staff_only(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;
    let ${singular} = ${Model}::factory().create().await?;

    app.get("${adminUrl}").await.assert_redirect_to("/login");
    app.get("${adminUrl}").acting_as(&customer).await.assert_forbidden();
    app.delete(format!("${adminUrl}/{}", ${singular}.id)).acting_as(&customer).await.assert_forbidden();

    Ok(())
}
`,
    );
}

// --- Registration ------------------------------------------------------------------------------

if (!modelOnly) {
    if (module) {
        update(adminParent, withModDeclaration(readFileSync(adminParent, 'utf8'), `pub mod ${table};`));
    } else {
        addSortedModule('src/http/handlers/admin/mod.rs', `pub mod ${table};`);
    }
}

// The models' mod.rs: a private `mod` and a `pub use`, each kept in sorted order.
{
    const path = `${root}src/models/mod.rs`;
    const exists = existsSync(path);
    // One entry per statement: rustfmt wraps a long `pub use` over several lines.
    const lines = [];
    for (const line of (exists ? readFileSync(path, 'utf8') : '').replaceAll('\r\n', '\n').trimEnd().split('\n')) {
        const open = lines.length > 0 && lines.at(-1).startsWith('pub use ') && !lines.at(-1).trimEnd().endsWith(';');
        if (open) {
            lines[lines.length - 1] += `\n${line}`;
        } else {
            lines.push(line);
        }
    }
    const mods = lines.filter((l) => /^(pub )?mod /.test(l));
    const uses = lines.filter((l) => l.startsWith('pub use '));
    const rest = lines.filter((l) => !/^(pub )?mod /.test(l) && !l.startsWith('pub use ') && l.trim() !== '');
    const modName = (l) => l.replace(/^(pub )?mod /, '').replace(';', '');
    const useName = (l) => l.replace('pub use ', '');
    mods.push(`mod ${singular};`);
    uses.push(`pub use ${singular}::{${Model}, ${Model}Factory};`);
    mods.sort((a, b) => (modName(a) < modName(b) ? -1 : 1));
    uses.sort((a, b) => (useName(a) < useName(b) ? -1 : 1));
    (exists ? update : write)(path, [...rest, ...mods, '', ...uses].join('\n') + '\n');
}

if (module) {
    // The module's lib.rs gets `pub mod models;` and the routes in one write.
    let lib = withModDeclaration(routesSource, 'pub mod models;');
    if (!modelOnly) {
        const indent = marker.match(/^\s*/)[0];
        const handler = (action) => `admin::${table}::${action}`;
        const precognitive = '.middleware(cms_kernel::http::precognition::precognitive)';
        const lines = [
            `route.get("/${table}", ${handler('index')});`,
            `route.get("/${table}/create", ${handler('create')});`,
            `route.post("/${table}", ${handler('store')})${precognitive};`,
            `route.get("/${table}/{${singular}}/edit", ${handler('edit')});`,
            `route.put("/${table}/{${singular}}", ${handler('update')})${precognitive};`,
            `route.delete("/${table}/{${singular}}", ${handler('destroy')});`,
        ];
        lib = lib.replace(marker, `${lines.map((line) => indent + line).join('\n')}\n\n${marker}`);
    }
    if (lib !== routesSource) update(routes, lib, modelOnly ? 'pub mod models' : adminUrl);

    const testsPath = `${root}tests/mod.rs`;
    if (existsSync(testsPath)) {
        update(testsPath, withModDeclaration(readFileSync(testsPath, 'utf8'), `mod ${table};`));
    } else {
        write(testsPath, `mod ${table};\n`);
    }

    const manifestPath = `${root}module.json`;
    const manifest = JSON.parse(readFileSync(manifestPath, 'utf8'));
    if (!manifest.tables?.includes(table)) {
        manifest.tables = [...(manifest.tables ?? []), table];
        update(manifestPath, `${JSON.stringify(manifest, null, 4)}\n`, `tables: ${manifest.tables.join(', ')}`);
    }
}

if (!modelOnly && !module) {
    const indent = '            ';
    const resourceRoutes = [
        `route.get("/${table}", crate::http::handlers::admin::${table}::index);`,
        `route.get("/${table}/create", crate::http::handlers::admin::${table}::create);`,
        `route.post("/${table}", crate::http::handlers::admin::${table}::store).middleware(crate::http::precognition::precognitive);`,
        `route.get("/${table}/{${singular}}/edit", crate::http::handlers::admin::${table}::edit);`,
        `route.put("/${table}/{${singular}}", crate::http::handlers::admin::${table}::update).middleware(crate::http::precognition::precognitive);`,
        `route.delete("/${table}/{${singular}}", crate::http::handlers::admin::${table}::destroy);`,
    ]
        .map((line) => indent + line)
        .join('\n');
    update(routes, routesSource.replace(marker, `${resourceRoutes}\n\n${marker}`), `/admin/${table}`);
}

if (!modelOnly) {
    // Translation keys: added with the English text so the checks pass; translate them.
    for (const locale of readdirSync('resources/lang').filter((code) => code !== 'en')) {
        const path = `${root}${module ? 'lang' : 'resources/lang'}/${locale}/admin.json`;
        const catalog = existsSync(path) ? JSON.parse(readFileSync(path, 'utf8')) : {};
        // A module's catalog needs only what the core doesn't translate already.
        const core = module ? JSON.parse(readFileSync(`resources/lang/${locale}/admin.json`, 'utf8')) : {};
        const added = [...strings].filter((key) => !(key in catalog) && !(key in core));
        added.forEach((key) => (catalog[key] = key));
        if (added.length)
            (existsSync(path) ? update : write)(
                path,
                JSON.stringify(catalog, null, 4) + '\n',
                `${added.length} keys to translate: ${added.join(', ')}`,
            );
    }
}

if (!skipGenerate) {
    console.log('\nFormatting, then generating TypeScript types and routes...');
    run('cargo', ['fmt']);
    // cargo fmt doesn't reach modules: build.rs includes them from a generated file.
    if (module) run('rustfmt', ['--edition', '2024', `${root}src/lib.rs`, `${root}tests/mod.rs`]);
    run('npm', ['run', '-s', 'check:fix']);
    run('npm', ['run', '-s', 'types:generate']);
    if (!modelOnly) run('npm', ['run', '-s', 'routes:generate']);
}

console.log(
    modelOnly
        ? `
${dryRun ? 'Dry run: nothing was written.\n' : ''}Next:
  1. cargo run -- migrate
  2. Add relationships, scopes and a policy in ${files.model} (database-and-models skill)
  3. cargo test ${module ? `--test modules ` : ''}${table}`
        : `
${dryRun ? 'Dry run: nothing was written.\n' : ''}Next:
  1. cargo run -- migrate
  2. Translate the new keys in ${module ? `${root}lang` : 'resources/lang'}/*/admin.json
  3. Add the screen to the sidebar in ${module ? `${root}resources/js/admin/nav.ts` : "resources/js/admin/nav.ts (the site's own sidebar entries, see docs/modules.md)"} if it needs one
  4. cargo test ${module ? `--test modules ` : ''}${table}`,
);
