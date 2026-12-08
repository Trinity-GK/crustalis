// Adds a migration, for the core or for a module. Migrations only go forward and run in name order.
//
//   npm run make:migration -- create_reviews_table                    database/migrations/
//   npm run make:migration -- add_rating_to_reviews --module=reviews  modules/reviews/database/migrations/
//
// `create_<table>_table` starts a new table and `add_<what>_to_<table>` alters one; any other name
// gets an empty migration. --dry-run shows the file without writing it. Then: cargo run -- migrate

import { existsSync } from 'node:fs';
import { create, fail, migrationFiles, migrationStamp, parseArgs } from './lib/scaffold.mjs';

const { positional, flags } = parseArgs();
const name = positional[0] ?? '';
if (!/^[a-z][a-z0-9_]*$/.test(name)) {
    fail('Usage: npm run make:migration -- <snake_case_name> [--module=<name>] [--dry-run]');
}

const module = typeof flags.module === 'string' ? flags.module : null;
if (module && !existsSync(`modules/${module}/module.json`)) {
    fail(`modules/${module} isn't a module (create one with npm run make:module -- ${module}).`);
}
const dir = module ? `modules/${module}/database/migrations` : 'database/migrations';

const taken = migrationFiles();
if (taken.some((file) => file.replace(/^\d{4}_\d{2}_\d{2}_\d{6}_/, '') === `${name}.rs`)) {
    fail(`A migration named ${name} already exists; choose a more specific name.`);
}

const created = /^create_([a-z0-9_]+)_table$/.exec(name)?.[1];
const altered = /^add_[a-z0-9_]+_to_([a-z0-9_]+)$/.exec(name)?.[1];

const body = created
    ? `    tx.schema()
        .create("${created}", |table| {
            table.id();
            table.string("name");
            table.timestamps();
        })
        .await`
    : altered
      ? `    tx.schema()
        .alter("${altered}", |table| {
            table.string("todo").nullable();
        })
        .await`
      : '    Ok(())';

create(
    `${dir}/${migrationStamp()}_${name}.rs`,
    `use laravel::db::AnyTransaction;

pub async fn migrate(${created || altered ? 'tx' : '_tx'}: &mut AnyTransaction<'_>) -> laravel::Result<()> {
${body}
}
`,
);

if (module && created) {
    console.log(`\nList "${created}" in modules/${module}/module.json "tables", so module:remove can name it.`);
}
console.log('Fill in the columns (database-and-models skill), then: cargo run -- migrate');
