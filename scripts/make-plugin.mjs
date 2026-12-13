// Scaffolds a plugin (installed at runtime from Admin → Plugins, see docs/features/plugins.md) that
// packs and installs as it is: plugin.json, a setting and a block, and by default Rust code built
// on the `cms-plugin` SDK with an admin screen, records and a daily run. It's its own project, so it
// can live in its own repository.
//
//   npm run make:plugin -- shop-notes                    code, in plugins/shop-notes
//   npm run make:plugin -- shop-notes --no-code          only plugin.json and a block template
//   npm run make:plugin -- shop-notes --dir=../shop-notes
//   npm run make:plugin -- shop-notes --name="Shop notes" --description="Notes for the shop team."
//
// Inside this checkout the code uses the SDK by path; elsewhere, from this CMS version's tag on
// GitHub. --dry-run lists what would be written and changes nothing.

import { readFileSync } from 'node:fs';
import { join, relative, resolve } from 'node:path';
import { cmsVersion } from './lib/modules.mjs';
import { create, fail, parseArgs, pascal, refuseExisting, title } from './lib/scaffold.mjs';

const REPOSITORY = 'https://github.com/Trinity-GK/crustalis';

const { positional, flags } = parseArgs();
const id = positional[0] ?? '';
if (!/^[a-z][a-z0-9-]{1,39}$/.test(id)) {
    fail(
        `${id ? `"${id}" isn't a plugin id.\n` : ''}` +
            'Usage: npm run make:plugin -- <id> [--no-code] [--dir=<folder>] [--name="…"] [--description="…"] [--dry-run]\n' +
            '  <id> is 2 to 40 lowercase letters, digits and dashes, starting with a letter',
    );
}

const code = !flags['no-code'];
const dir = (typeof flags.dir === 'string' ? flags.dir : `plugins/${id}`).replaceAll('\\', '/').replace(/\/$/, '');
const name = typeof flags.name === 'string' ? flags.name : title(id);
const description =
    typeof flags.description === 'string' ? flags.description : `${name}: describe what this plugin adds.`;
const crate = id.replaceAll('-', '_');
const Type = pascal(id);

refuseExisting([dir]);

const version = cmsVersion(process.cwd());
// Plugins name the plugin API's version, which stays 1.x while the plugin API doesn't break.
const api = readFileSync(join(process.cwd(), 'modules/plugins/src/package.rs'), 'utf8').match(
    /pub const PLUGIN_API: &str = "(\d+)\.(\d+)\.\d+";/,
);
if (!api) throw new Error('modules/plugins/src/package.rs has no PLUGIN_API');
const [major, minor] = [Number(api[1]), Number(api[2])];
const cms = `>=${major}.${minor}, <${major + 1}`;

const manifest = {
    id,
    name,
    version: '0.1.0',
    cms,
    description,
    author: '',
    settings: [{ key: 'greeting', label: 'Greeting', kind: 'text', max: 80, default: `Hello from ${name}` }],
    blocks: [{ kind: id, label: name, example: code ? 'Your text here.' : 'text: Your text here.' }],
};
if (code) {
    manifest.code = {
        capabilities: ['records'],
        screens: [{ path: '', label: name, icon: 'i-lucide-puzzle' }],
        schedule: ['daily'],
    };
}
create(`${dir}/plugin.json`, `${JSON.stringify(manifest, null, 4)}\n`);

if (!code) {
    create(
        `${dir}/blocks/${id}.html`,
        `<div class="not-prose cms-block cms-cta">
    <div class="cms-block-body">
        <h2 class="cms-block-title">{{ settings.greeting }}</h2>
        {{#text}}
        <p class="cms-block-text">{{ text }}</p>
        {{/text}}
    </div>
</div>
`,
    );
}

// --- Rust ----------------------------------------------------------------------------------------

if (code) {
    const inside = !relative(process.cwd(), resolve(dir)).startsWith('..');
    const sdk = inside
        ? `{ path = "${relative(resolve(dir), resolve('modules/plugins/sdk')).replaceAll('\\', '/')}" }`
        : `{ git = "${REPOSITORY}", tag = "v${version}" }`;

    create(
        `${dir}/Cargo.toml`,
        `[package]
name = "${crate}"
version = "0.1.0"
edition = "2024"
publish = false

[lib]
crate-type = ["cdylib"]

[dependencies]
cms-plugin = ${sdk}

[profile.release]
opt-level = "s"
lto = true
strip = true

# A plugin is its own project, built for wasm32-unknown-unknown.
[workspace]
`,
    );

    create(
        `${dir}/src/lib.rs`,
        `//! ${name}: a block, an admin screen with notes kept in records, and a daily run. Build it with
//! \`cargo build --release --target wasm32-unknown-unknown\`; README.md has the rest.

use cms_plugin::serde_json::Value;
use cms_plugin::ui::{Field, Screen};
use cms_plugin::{AdminAnswer, Plugin, Request, escape, records, setting};

struct ${Type};

impl Plugin for ${Type} {
    /// The \`${id}\` block: the greeting from the plugin's settings, then the block's text.
    fn render_block(_kind: &str, source: &str) -> Option<String> {
        let greeting: String = setting("greeting").unwrap_or_default();
        Some(format!(
            r#"<div class="not-prose cms-block cms-cta"><div class="cms-block-body"><h2 class="cms-block-title">{}</h2><p class="cms-block-text">{}</p></div></div>"#,
            escape(&greeting),
            escape(source.trim())
        ))
    }

    fn admin_screen(request: Request) -> AdminAnswer {
        match (request.method.as_str(), request.path.as_str()) {
            ("POST", "/notes") => add_note(&request),
            _ => AdminAnswer::screen(&notes_screen()),
        }
    }

    /// Daily, on each site the plugin is on: notes when it last ran, shown on its screen.
    fn on_schedule(_name: &str) {
        if let Err(error) = records::put("runs", "last", &cms_plugin::now().to_string()) {
            cms_plugin::log::warning(&error);
        }
    }
}

cms_plugin::export!(${Type});

fn notes_screen() -> Screen {
    let notes: Vec<Vec<String>> = records::list("notes", None, 100)
        .unwrap_or_default()
        .into_iter()
        .map(|(_, text)| vec![text])
        .collect();
    let last_run = records::get("runs", "last")
        .ok()
        .flatten()
        .unwrap_or_else(|| "Not yet".to_owned());
    Screen::new("${name}")
        .description("Notes the plugin keeps on this site.")
        .stats(&[("Last daily run", last_run)])
        .table(&["Note"], notes, "No notes yet.")
        .form("/notes", "Add note", vec![Field::text("text", "Note").required()])
}

fn add_note(request: &Request) -> AdminAnswer {
    let values: Value = request.json().unwrap_or_default();
    let text = values["text"].as_str().unwrap_or_default().trim();
    if text.is_empty() {
        return AdminAnswer::invalid(&[("text", "Write a note.")]);
    }
    let count = records::list("notes", None, 100).map(|notes| notes.len()).unwrap_or_default();
    let key = format!("{:020}-{count:03}", cms_plugin::now());
    match records::put("notes", &key, text) {
        Ok(()) => AdminAnswer::redirect("", Some("Note added.")),
        Err(error) => AdminAnswer::invalid(&[("text", &error)]),
    }
}
`,
    );

    create(`${dir}/.gitignore`, 'target/\n*.cmsplugin\n');
}

// --- README --------------------------------------------------------------------------------------

const build = code
    ? `## Build

\`\`\`shell
rustup target add wasm32-unknown-unknown     # once
cargo build --release --target wasm32-unknown-unknown
\`\`\`

`
    : '';
const codeFlag = code ? ` --code ${dir}/target/wasm32-unknown-unknown/release/${crate}.wasm` : '';

create(
    `${dir}/README.md`,
    `# ${name}

${description}

A plugin for [Crustalis](${REPOSITORY}) ${major}.${minor} or later, installed from **Admin → System → Plugins** without a rebuild. The [plugin guide](${REPOSITORY}/blob/main/docs/features/plugins.md) explains every part of \`plugin.json\`${code ? ' and the SDK' : ''}.

${build}## Pack and sign

Run these in a Crustalis checkout (\`cargo run --\` there, or \`app\` in its Docker image):

\`\`\`shell
cargo run -- plugins:keygen        # once: a public key for the sites' PLUGINS_TRUSTED_KEYS, and your secret key
PLUGINS_SIGNING_KEY=<secret> cargo run -- plugins:pack ${dir}${codeFlag}
\`\`\`

That checks the plugin as a site would and writes \`${id}-0.1.0.cmsplugin\`. Without \`PLUGINS_SIGNING_KEY\` it's unsigned, which only sites with \`PLUGINS_ALLOW_UNSIGNED=true\` accept: fine on your own machine, never in production.

## Install

Upload the \`.cmsplugin\` file under **Admin → System → Plugins**, check what it asks for, and switch it on for a site. Then:

- add the **${name}** block to a page${code ? `;\n- open **${name}** in the admin's sidebar to keep notes;\n- the daily run needs the scheduler (\`plugins:schedule daily\` runs it by hand)` : ''}.
`,
);
