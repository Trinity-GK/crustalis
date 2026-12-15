//! What a CMS release changes, read for one site: its notes, as the release list publishes them
//! (each release's CHANGELOG section), and the files it changes since the site's version, from the
//! CMS repository's comparison of the two tags. Admin → System holds them against the modules the
//! site has (src/support/updates.rs).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

const MAX_NOTES: usize = 200;
const MAX_TEXT: usize = 4000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub enum NoteKind {
    Change,
    Fixed,
    Security,
    /// A note that is all upgrade notes, without a change of its own.
    Upgrade,
}

/// One entry of a release's notes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub kind: NoteKind,
    /// Markdown, without its `**Fixed:**` label.
    pub text: String,
    /// Its sub-entries, Markdown.
    pub details: Vec<String>,
    /// What it needs from the site when upgrading, Markdown.
    pub upgrade: Option<String>,
    /// The modules it names. None: it's about the CMS as a whole.
    pub modules: Vec<String>,
    /// It concerns this site: it names no module, or one the site has. Set when it's shown.
    #[serde(default)]
    pub here: bool,
}

/// A release's notes: its opening paragraph and its entries.
pub fn parse(body: &str, known: &BTreeSet<String>) -> (String, Vec<Note>) {
    let mut summary = Vec::new();
    let mut notes: Vec<Note> = Vec::new();
    let mut section: Option<NoteKind> = None;
    // Where a continued line goes: the entry itself, or its last sub-entry.
    let mut in_detail = false;

    for line in body.lines() {
        let trimmed = line.trim();
        if let Some(heading) = trimmed.strip_prefix("### ") {
            section = heading.to_lowercase().contains("upgrade").then_some(NoteKind::Upgrade);
            continue;
        }
        if let Some(text) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
            if notes.len() == MAX_NOTES {
                break;
            }
            notes.push(entry(text, section));
            in_detail = false;
            continue;
        }
        let Some(note) = notes.last_mut() else {
            if !trimmed.is_empty() && !trimmed.starts_with('#') {
                summary.push(trimmed);
            }
            continue;
        };
        if let Some(text) = trimmed.strip_prefix("- ").filter(|_| line.starts_with(' ')) {
            match label(text, "Upgrade notes") {
                Some(upgrade) => note.upgrade = Some(join(note.upgrade.take(), upgrade)),
                None => note.details.push(text.to_owned()),
            }
            in_detail = true;
        } else if !trimmed.is_empty() {
            match (in_detail, note.details.last_mut()) {
                (true, Some(detail)) => *detail = join(Some(std::mem::take(detail)), trimmed),
                _ => note.text = join(Some(std::mem::take(&mut note.text)), trimmed),
            }
        }
    }

    for note in &mut notes {
        note.text = cap(&note.text);
        note.details.iter_mut().for_each(|detail| *detail = cap(detail));
        note.upgrade = note.upgrade.as_deref().map(cap);
        let all = [note.text.as_str(), note.upgrade.as_deref().unwrap_or_default()]
            .into_iter()
            .chain(note.details.iter().map(String::as_str))
            .collect::<Vec<_>>()
            .join("\n");
        note.modules = mentions(&all, known);
    }

    (cap(&summary.join(" ")), notes)
}

fn entry(text: &str, section: Option<NoteKind>) -> Note {
    let text = text.trim();
    let (kind, text) = if let Some(rest) = label(text, "Security") {
        (NoteKind::Security, rest)
    } else if let Some(rest) = label(text, "Fixed") {
        (NoteKind::Fixed, rest)
    } else if let Some(rest) = label(text, "Upgrade notes") {
        (NoteKind::Upgrade, rest)
    } else {
        (section.unwrap_or(NoteKind::Change), text)
    };
    let upgrade = (kind == NoteKind::Upgrade).then(|| text.to_owned());

    Note {
        kind,
        text: if upgrade.is_some() {
            String::new()
        } else {
            text.to_owned()
        },
        details: Vec::new(),
        upgrade,
        modules: Vec::new(),
        here: false,
    }
}

/// The text after a bold label such as `**Fixed:**` or `**Upgrade notes (import map):**`.
fn label<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let rest = text.strip_prefix("**")?.strip_prefix(name)?;
    let end = rest.find("**")?;
    rest[..end].ends_with(':').then(|| rest[end + 2..].trim_start())
}

fn join(first: Option<String>, more: &str) -> String {
    match first {
        Some(first) if !first.is_empty() => format!("{first} {more}"),
        _ => more.to_owned(),
    }
}

fn cap(text: &str) -> String {
    match text.char_indices().nth(MAX_TEXT) {
        Some((at, _)) => format!("{}…", &text[..at]),
        None => text.to_owned(),
    }
}

/// The modules of `known` a note names: by its guide, its crate, its folder, a command that adds
/// it, a permission, route or address of its, "the … module", its admin screen, or a name of two
/// words written with a dash ("web-push").
pub fn mentions(text: &str, known: &BTreeSet<String>) -> Vec<String> {
    let lower = text.to_lowercase();
    known
        .iter()
        .filter(|name| {
            let dashed = name.replace('_', "-");
            let spaced = name.replace('_', " ");
            [
                format!("docs/modules/{name}.md"),
                format!("docs/features/{dashed}.md"),
                format!("module:add {name}"),
                format!("cms_module_{name}"),
                format!("cms-module-{dashed}"),
                format!("modules/{name}/"),
                format!("`{name}."),
                format!("`/{name}/"),
                format!("admin → {spaced}"),
            ]
            .iter()
            .any(|needle| lower.contains(needle.as_str()))
                || word_before(&lower, &format!("{spaced} module"))
                || (name.contains('_') && word_before(&lower, &dashed))
        })
        .cloned()
        .collect()
}

/// `needle` appears in `text` at the start of a word.
fn word_before(text: &str, needle: &str) -> bool {
    text.match_indices(needle).any(|(at, _)| {
        text[..at]
            .chars()
            .next_back()
            .is_none_or(|before| !before.is_alphanumeric() && before != '_' && before != '`')
    })
}

/// What a release changes in the code, by module.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Changes {
    /// Changed modules by name, and the kernel as `""`.
    pub parts: BTreeMap<String, Part>,
    /// Settings `.env.example` gained.
    pub settings: Vec<NewSetting>,
    /// The comparison listed every changed file.
    pub complete: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Part {
    pub files: u32,
    /// Names of the migrations it adds, without their date.
    pub migrations: Vec<String>,
    /// A module new in this release.
    pub added: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewSetting {
    pub name: String,
    /// `.env.example` has it commented out: a site may leave it unset.
    pub optional: bool,
}

/// Reads the files of a GitHub comparison (`compare/v1...v2`): `filename`, `status` and `patch`.
pub fn changes(files: &[Value], complete: bool) -> Changes {
    let mut changes = Changes {
        complete,
        ..Changes::default()
    };
    let mut added_settings = BTreeMap::new();
    let mut removed_settings = BTreeSet::new();

    for file in files {
        let Some(path) = file["filename"].as_str() else {
            continue;
        };
        let status = file["status"].as_str().unwrap_or_default();

        if matches!(path, ".env.example" | "docker/compose.env.example") {
            for line in file["patch"].as_str().unwrap_or_default().lines() {
                if let Some((name, optional)) = setting(line, '+') {
                    added_settings.entry(name).or_insert(optional);
                } else if let Some((name, _)) = setting(line, '-') {
                    removed_settings.insert(name);
                }
            }
            continue;
        }

        let (part, inner) = match path.strip_prefix("modules/").and_then(|rest| rest.split_once('/')) {
            Some((module, inner)) => (module, inner),
            None if ["src/", "crates/", "database/", "resources/", "app/"]
                .iter()
                .any(|kernel| path.starts_with(kernel)) =>
            {
                ("", path)
            }
            None => continue,
        };
        if inner.starts_with("tests/") {
            continue;
        }
        let entry = changes.parts.entry(part.to_owned()).or_default();
        entry.files += 1;
        entry.added |= inner == "module.json" && status == "added";
        if status == "added"
            && let Some(file) = inner.strip_prefix("database/migrations/")
        {
            entry.migrations.push(migration_name(file));
        }
    }

    changes.settings = added_settings
        .into_iter()
        .filter(|(name, _)| !removed_settings.contains(name))
        .map(|(name, optional)| NewSetting { name, optional })
        .collect();
    changes
}

/// `+NAME=value` or `+# NAME=value` in a diff of `.env.example`.
fn setting(line: &str, sign: char) -> Option<(String, bool)> {
    let line = line.strip_prefix(sign)?;
    if line.starts_with(sign) {
        return None;
    }
    let (optional, line) = match line.strip_prefix('#') {
        Some(rest) => (true, rest.trim_start()),
        None => (false, line),
    };
    let name = line.split_once('=')?.0;
    let valid = name.len() > 1
        && name.starts_with(|c: char| c.is_ascii_uppercase())
        && name
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
    valid.then(|| (name.to_owned(), optional))
}

/// `2027_01_20_000001_unlisted_image_addresses.rs` → `unlisted_image_addresses`.
fn migration_name(file: &str) -> String {
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    let mut parts = stem.splitn(5, '_');
    let stamped = (0..4).all(|_| {
        parts
            .next()
            .is_some_and(|part| part.chars().all(|c| c.is_ascii_digit()))
    });
    match (stamped, parts.next()) {
        (true, Some(name)) => name.to_owned(),
        _ => stem.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn known(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn notes_are_read_entry_by_entry() {
        let body = "A security release. Upgrade with `npm run cms:update`;\nnothing else needs you.\n\n\
            - **Security:** the private bookings calendar address couldn't be withdrawn. Staff can now make a\n  new one under **Admin → Bookings**.\n\
            - **Members can report** ([Reports](docs/features/reports.md)). A new reports module.\n  \
              - AI assistants read the queue with `reports_list`.\n  \
              - **Upgrade notes:** grant `reports.manage` in Admin → Roles.\n\
            - **Fixed:** emails named the default site.\n";
        let (summary, notes) = parse(body, &known(&["bookings", "reports", "email"]));

        assert_eq!(
            summary,
            "A security release. Upgrade with `npm run cms:update`; nothing else needs you."
        );
        assert_eq!(notes.len(), 3);
        assert_eq!(notes[0].kind, NoteKind::Security);
        assert!(notes[0].text.ends_with("under **Admin → Bookings**."));
        assert_eq!(notes[0].modules, ["bookings"]);
        assert_eq!(notes[1].kind, NoteKind::Change);
        assert_eq!(notes[1].details, ["AI assistants read the queue with `reports_list`."]);
        assert_eq!(
            notes[1].upgrade.as_deref(),
            Some("grant `reports.manage` in Admin → Roles.")
        );
        assert_eq!(notes[1].modules, ["reports"]);
        assert_eq!(notes[2].kind, NoteKind::Fixed);
        assert!(notes[2].modules.is_empty(), "\"emails\" isn't the email module");
    }

    #[test]
    fn a_note_of_upgrade_notes_alone_is_one() {
        let (_, notes) = parse(
            "- **Upgrade notes:** a test that opens those screens needs `sudo()`.\n\n### Upgrade notes\n\n- Run `npm run module:add oauth`.",
            &known(&["oauth"]),
        );
        assert_eq!(notes[0].kind, NoteKind::Upgrade);
        assert_eq!(
            notes[0].upgrade.as_deref(),
            Some("a test that opens those screens needs `sudo()`.")
        );
        assert_eq!(notes[1].kind, NoteKind::Upgrade);
        assert_eq!(notes[1].modules, ["oauth"]);
    }

    #[test]
    fn modules_are_named_by_crate_folder_or_name() {
        let names = known(&["pages", "co_editing", "api", "seo"]);
        assert_eq!(mentions("use `cms_module_pages::support`", &names), ["pages"]);
        assert_eq!(mentions("see docs/features/co-editing.md", &names), ["co_editing"]);
        assert_eq!(mentions("The api module now requires oauth", &names), ["api"]);
        assert!(mentions("the rapi module", &names).is_empty());
        assert_eq!(
            mentions("web-push subscriptions and `/api/v1`", &known(&["web_push", "api"])),
            ["api", "web_push"]
        );
        assert_eq!(
            mentions("a site with seo… the `seo.manage` permission", &names),
            ["seo"]
        );
    }

    #[test]
    fn a_comparison_says_what_changed_where() {
        let files = [
            json!({ "filename": "modules/media/database/migrations/2027_01_20_000001_unlisted_image_addresses.rs", "status": "added" }),
            json!({ "filename": "modules/media/src/lib.rs", "status": "modified" }),
            json!({ "filename": "modules/media/tests/mod.rs", "status": "modified" }),
            json!({ "filename": "modules/reports/module.json", "status": "added" }),
            json!({ "filename": "src/support/updates.rs", "status": "modified" }),
            json!({ "filename": "docs/upgrading.md", "status": "modified" }),
            json!({
                "filename": ".env.example",
                "status": "modified",
                "patch": "@@ -1,3 +1,5 @@\n-OLD_NAME=1\n+NEW_NAME=1\n+# OPTIONAL_THING=off\n+MOVED=1\n-MOVED=1\n # comment",
            }),
        ];
        let changes = changes(&files, true);

        assert_eq!(changes.parts["media"].files, 2);
        assert_eq!(changes.parts["media"].migrations, ["unlisted_image_addresses"]);
        assert!(changes.parts["reports"].added);
        assert_eq!(changes.parts[""].files, 1);
        assert!(!changes.parts.contains_key("docs"));
        assert_eq!(
            changes.settings,
            [
                NewSetting {
                    name: "NEW_NAME".into(),
                    optional: false
                },
                NewSetting {
                    name: "OPTIONAL_THING".into(),
                    optional: true
                },
            ]
        );
    }
}
