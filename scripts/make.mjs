// `npm run make`: every generator, with an example. Each one prints the files it created or updated,
// refuses to overwrite an existing file, and takes --dry-run to show what it would write.

console.log(`Generators (each takes --dry-run; details in .agents/skills/cms-generators/SKILL.md):

  npm run make:page -- pricing                   public page at /pricing: handler, route, Vue page, test
  npm run make:page -- admin/reports             staff page at /admin/reports
  npm run make:resource -- projects title:string body:text? done:bool budget:int?
                                                 admin CRUD: migration, model + factory, handlers, routes,
                                                 list and form pages, translations, tests
  npm run make:model -- projects title:string    migration, model + factory and a test, no screens
                                                 make:resource and make:model take --module=<name> too
  npm run make:migration -- add_rating_to_reviews [--module=reviews]
                                                 an empty, create_<table>_table or add_<x>_to_<table> migration
  npm run make:module -- reviews [--site] [--admin] [--description="…"] [--no-add]
                                                 an add-on in modules/reviews: manifest, on/off setting,
                                                 site and admin pages, sidebar entry, translations, tests
  npm run make:plugin -- shop-notes [--no-code] [--dir=../shop-notes]
                                                 a plugin installed at runtime: plugin.json, a block, and
                                                 Rust code with an admin screen, records and a daily run

  Field types: string, text, bool, int; a trailing ? makes one optional (not bool).

Modules: npm run module:list | module:add <name> | module:remove <name>
Framework: cargo run -- list (make:user, migrate, route:list, …)`);
