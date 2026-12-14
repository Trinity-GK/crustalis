//! The sites this installation serves (docs/multi-site.md): their names, the host names that pick
//! them, their languages and whether they share the media library. Only admins manage sites; they
//! are the ones who work across all of them.

use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;
use ts_rs::TS;

use cms_kernel::http::precognition::Form;
use cms_kernel::models::{Site, SitePolicy, User};
use cms_kernel::support::audit::Entry;
use cms_kernel::support::i18n::LocaleConfig;

const MAX_HOSTS: usize = 20;

#[laravel::input]
#[validate(authorize(SitePolicy::manage))]
pub struct SiteInput {
    #[validate(required, max_length(255))]
    name: String,
    #[validate(bail, required, max_length(64), regex(r"\A[a-z0-9]+(?:-[a-z0-9]+)*\z").message("The key may only contain lowercase letters, numbers and single dashes."))]
    key: String,
    /// Host names, one per line.
    #[validate(max_length(2000))]
    hosts: Option<String>,
    #[serde(default)]
    shared_media: bool,
    /// The languages it offers; none for all of the app's.
    #[serde(default)]
    locales: Vec<String>,
    default_locale: Option<String>,
}

/// A site as the list and form show it.
#[derive(Serialize, TS)]
#[ts(export, rename = "SiteDetails")]
pub struct SiteRow {
    pub id: u64,
    pub key: String,
    pub name: String,
    pub hosts: Vec<String>,
    pub shared_media: bool,
    pub locales: Vec<String>,
    pub default_locale: Option<String>,
    pub is_default: bool,
}

impl SiteRow {
    fn of(site: &Site) -> Self {
        let (locales, default_locale) = site.languages();
        Self {
            id: site.id,
            key: site.key.clone(),
            name: site.name.clone(),
            hosts: site.host_names(),
            shared_media: site.shared_media,
            locales,
            default_locale,
            is_default: site.id == cms_kernel::models::DEFAULT_SITE,
        }
    }
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    laravel::abort_unless(user.is_admin(), 403)?;
    let sites: Vec<SiteRow> = Site::query()
        .order_by(Site::id.asc())
        .get()
        .await?
        .iter()
        .map(SiteRow::of)
        .collect();

    Ok(inertia::render("admin/sites/Index", props! { "rows" => sites }))
}

pub async fn create(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    laravel::abort_unless(user.is_admin(), 403)?;

    Ok(inertia::render(
        "admin/sites/Form",
        props! { "record" => None::<SiteRow>, "languages" => app_languages() },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Form(input): Form<SiteInput>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(user.is_admin(), 403)?;
    let accepted = accept(&input, None).await?;

    let site = create!(Site {
        key: input.key.trim(),
        name: input.name.trim(),
        hosts: accepted.hosts,
        shared_media: input.shared_media,
        locales: accepted.locales,
        default_locale: accepted.default_locale,
    })
    .await?;

    Entry::new("site.created", format!("Added site “{}”", site.name))
        .by(user.id)
        .on("site", site.id)
        .record()
        .await;
    inertia::flash("toast", "Site added. Requests to its host names now open it.")?;

    Ok(redirect!(index))
}

pub async fn edit(Authenticated(user): Authenticated<User>, site: Site) -> laravel::Result<Page> {
    laravel::abort_unless(user.is_admin(), 403)?;

    Ok(inertia::render(
        "admin/sites/Form",
        props! { "record" => SiteRow::of(&site), "languages" => app_languages() },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut site: Site,
    Form(input): Form<SiteInput>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(user.is_admin(), 403)?;
    let accepted = accept(&input, Some(site.id)).await?;

    update!(site {
        key: input.key.trim(),
        name: input.name.trim(),
        hosts: accepted.hosts,
        shared_media: input.shared_media,
        locales: accepted.locales,
        default_locale: accepted.default_locale,
    })
    .await?;

    Entry::new("site.updated", format!("Changed site “{}”", site.name))
        .by(user.id)
        .on("site", site.id)
        .record()
        .await;
    inertia::flash("toast", "Site saved.")?;

    Ok(redirect!(index))
}

/// The languages the app has, which a site picks from.
fn app_languages() -> Vec<String> {
    laravel::config().section::<LocaleConfig>().supported()
}

struct Accepted {
    hosts: String,
    locales: Option<String>,
    default_locale: Option<String>,
}

/// Checks what the input rules can't see: each host name, that no other site has it or the key,
/// and that the languages are the app's. `editing` is the site being saved, if it exists.
async fn accept(input: &SiteInput, editing: Option<u64>) -> laravel::Result<Accepted> {
    let hosts: Vec<String> = input
        .hosts
        .as_deref()
        .unwrap_or_default()
        .split_whitespace()
        .map(str::to_lowercase)
        .collect();
    if hosts.len() > MAX_HOSTS {
        invalid!(hosts => "A site can have at most 20 host names.");
    }
    for host in &hosts {
        if !is_host_name(host) {
            invalid!(hosts => "Enter host names like shop.example.com, one per line, without https://, a port or a path.");
        }
    }
    for other in Site::query()
        .get()
        .await?
        .into_iter()
        .filter(|other| Some(other.id) != editing)
    {
        if other.key == input.key.trim() {
            invalid!(key => "Another site already has this key.");
        }
        if other.host_names().iter().any(|taken| hosts.contains(taken)) {
            invalid!(hosts => "Another site already answers on one of these host names.");
        }
    }

    let available = app_languages();
    if input.locales.iter().any(|locale| !available.contains(locale)) {
        invalid!(locales => "Choose from the app's languages.");
    }
    let default_locale = input.default_locale.clone().filter(|locale| !locale.is_empty());
    if let Some(default) = &default_locale {
        let offered = input.locales.is_empty() || input.locales.contains(default);
        if !available.contains(default) || !offered {
            invalid!(default_locale => "The main language must be one the site offers.");
        }
    }

    Ok(Accepted {
        hosts: serde_json::to_string(&hosts)?,
        locales: (!input.locales.is_empty()).then(|| input.locales.join(",")),
        default_locale,
    })
}

/// `shop.example.com` or `shop.localhost`: letters, digits, dashes and dots. Ports don't pick a
/// site (requests are matched on the host name alone), so none is allowed.
fn is_host_name(host: &str) -> bool {
    !host.is_empty()
        && host.len() <= 253
        && host.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        })
}

#[cfg(test)]
mod tests {
    use super::is_host_name;

    #[test]
    fn host_names_are_checked() {
        assert!(is_host_name("shop.example.com"));
        assert!(is_host_name("shop.localhost"));
        assert!(!is_host_name("shop.localhost:8000"));
        assert!(!is_host_name("https://shop.example.com"));
        assert!(!is_host_name("shop.example.com/path"));
        assert!(!is_host_name("-bad.example.com"));
        assert!(!is_host_name("shop..example.com"));
    }
}
