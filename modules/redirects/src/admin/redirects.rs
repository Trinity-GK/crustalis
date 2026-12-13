//! Redirects staff add by hand (`redirects.manage`), shown with the automatic ones renamed pages
//! leave behind. A redirect applies only where nothing else answers (see `not_found`).

use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;
use ts_rs::TS;

use cms_kernel::http::precognition::Form;
use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;
use cms_module_pages::models::PageRedirect;

use crate::models::{NotFoundPath, SiteRedirect, is_system_path, normalize_path};

#[laravel::input]
#[validate(authenticated)]
pub struct RedirectInput {
    #[validate(required, max_length(255))]
    from_path: String,
    #[validate(required, max_length(2048))]
    to: String,
    /// 301 or 302.
    #[validate(required)]
    status: i64,
    #[validate(max_length(500))]
    note: Option<String>,
    /// Made from the 404 log: back there afterwards, for the next path.
    #[serde(default)]
    from_log: bool,
}

#[laravel::query]
pub struct CreateQuery {
    from: Option<String>,
}

#[laravel::query]
pub struct ListQuery {
    #[default]
    search: String,
}

/// An old page address, read-only: it follows the page wherever it moves.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub(crate) struct PageMove {
    from_path: String,
    to: String,
}

/// The redirects the list's search finds; the exports module downloads the same.
pub fn filtered(query: &ListQuery) -> laravel::db::Builder<SiteRedirect> {
    let mut redirects = SiteRedirect::on_site();
    let search = query.search.trim().to_owned();
    if !search.is_empty() {
        let pattern = format!("%{}%", cms_kernel::support::queries::escape_like(&search));
        redirects = redirects.filter(SiteRedirect::from_path.like(pattern.clone()) | SiteRedirect::to.like(pattern));
    }
    redirects
}

pub async fn index(Query(query): Query<ListQuery>) -> laravel::Result<Page> {
    let redirects = filtered(&query)
        .order_by(SiteRedirect::from_path)
        .paginate(50)
        .await?
        .with_query_string();

    Ok(inertia::render(
        "admin/redirects/Index",
        props! { redirects, "search" => query.search.trim(), "pageMoves" => page_moves().await? },
    ))
}

/// The latest 200 old page addresses and where each leads now.
pub(crate) async fn page_moves() -> laravel::Result<Vec<PageMove>> {
    let mut page_moves = Vec::new();
    for moved in PageRedirect::query()
        .order_by(PageRedirect::id.desc())
        .limit(200)
        .get()
        .await?
    {
        let from_path = cms_module_pages::models::page_path(&moved.locale, &moved.slug);
        if let Some(to) = PageRedirect::target(&moved.locale, &moved.slug).await? {
            page_moves.push(PageMove { from_path, to });
        }
    }
    Ok(page_moves)
}

pub async fn create(Query(query): Query<CreateQuery>) -> laravel::Result<Page> {
    let from = query.from.as_deref().and_then(normalize_path).unwrap_or_default();

    Ok(inertia::render(
        "admin/redirects/Form",
        props! { "redirect" => None::<SiteRedirect>, "from" => from },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Form(input): Form<RedirectInput>,
) -> laravel::Result<Redirect> {
    add(&user, &input).await?;
    inertia::flash("toast", "Redirect added.")?;

    Ok(match input.from_log {
        true => Redirect::to("/admin/not-found"),
        false => redirect!(index),
    })
}

/// Adds the redirect `input` describes, once it checks out, and drops its path from the 404 log.
pub(crate) async fn add(user: &User, input: &RedirectInput) -> laravel::Result<SiteRedirect> {
    let (from_path, to) = checked(input, None).await?;

    let redirect = create!(SiteRedirect {
        from_path: &from_path,
        to: &to,
        status: input.status,
        note: note(input),
        hits: 0i64,
    })
    .await?;
    // It's handled now.
    NotFoundPath::on_site()
        .filter(NotFoundPath::path.eq(&from_path))
        .delete()
        .await?;

    Entry::new("redirect.created", format!("Added a redirect from {from_path}"))
        .by(user.id)
        .on("redirect", redirect.id)
        .record()
        .await;

    Ok(redirect)
}

pub async fn edit(site_redirect: SiteRedirect) -> laravel::Result<Page> {
    Ok(inertia::render(
        "admin/redirects/Form",
        props! { "redirect" => site_redirect, "from" => "" },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut site_redirect: SiteRedirect,
    Form(input): Form<RedirectInput>,
) -> laravel::Result<Redirect> {
    let (from_path, to) = checked(&input, Some(site_redirect.id)).await?;

    update!(site_redirect {
        from_path: &from_path,
        to: &to,
        status: input.status,
        note: note(&input),
    })
    .await?;

    Entry::new("redirect.updated", format!("Changed the redirect from {from_path}"))
        .by(user.id)
        .on("redirect", site_redirect.id)
        .record()
        .await;

    inertia::flash("toast", "Redirect saved.")?;

    Ok(redirect!(index))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    site_redirect: SiteRedirect,
) -> laravel::Result<Redirect> {
    remove(&user, site_redirect).await?;
    inertia::flash("toast", "Redirect removed.")?;

    Ok(redirect!(index))
}

pub(crate) async fn remove(user: &User, site_redirect: SiteRedirect) -> laravel::Result<()> {
    let (id, from_path) = (site_redirect.id, site_redirect.from_path.clone());
    site_redirect.delete().await?;

    Entry::new("redirect.deleted", format!("Removed the redirect from {from_path}"))
        .by(user.id)
        .on("redirect", id)
        .record()
        .await;

    Ok(())
}

fn note(input: &RedirectInput) -> Option<String> {
    input
        .note
        .as_deref()
        .map(str::trim)
        .filter(|note| !note.is_empty())
        .map(str::to_owned)
}

/// The normalized source and target, or why they can't be saved: no system paths, no target that's
/// the source itself, and no chains (a target that is itself redirected, or a source others point
/// at), which also rules out loops.
async fn checked(input: &RedirectInput, editing: Option<u64>) -> laravel::Result<(String, String)> {
    if !matches!(input.status, 301 | 302) {
        invalid!(status => "Choose permanent (301) or temporary (302).");
    }
    let Some(from_path) = normalize_path(&input.from_path) else {
        invalid!(from_path => "Enter a path on this site, starting with /.");
    };
    if is_system_path(&from_path) {
        invalid!(from_path => "The admin, sign-in and system paths can't be redirected.");
    }
    if let Some(existing) = SiteRedirect::for_path(&from_path).await?
        && Some(existing.id) != editing
    {
        invalid!(from_path => "This path already redirects. Edit that redirect instead.");
    }

    let raw = input.to.trim();
    let to = match SiteRedirect::is_local(raw) {
        true => match normalize_path(raw) {
            Some(path) => {
                // A query string on a local target is kept as typed.
                raw.find('?').map_or(path.clone(), |at| format!("{path}{}", &raw[at..]))
            }
            None => invalid!(to => "Enter a path on this site starting with /, or a full http(s) address."),
        },
        false => match url::Url::parse(raw) {
            Ok(url) if matches!(url.scheme(), "http" | "https") && url.host_str().is_some() => url.to_string(),
            _ => invalid!(to => "Enter a path on this site starting with /, or a full http(s) address."),
        },
    };

    if SiteRedirect::is_local(&to) {
        let target = normalize_path(&to).unwrap_or_default();
        if target == from_path {
            invalid!(to => "A redirect can't point at itself.");
        }
        if SiteRedirect::for_path(&target)
            .await?
            .is_some_and(|other| Some(other.id) != editing)
        {
            invalid!(to => "That path redirects somewhere else. Point straight at the final address.");
        }
    }

    let pointing_here = SiteRedirect::on_site()
        .filter(SiteRedirect::to.eq(&from_path) | SiteRedirect::to.starts_with(format!("{from_path}?")))
        .get()
        .await?
        .into_iter()
        .any(|other| Some(other.id) != editing);
    if pointing_here {
        invalid!(from_path => "Another redirect points at this path. Change that one to the final address first.");
    }

    Ok((from_path, to))
}
