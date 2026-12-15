//! Settings → Public profile: a member turns their profile on and fills it in (PROFILE-1 to
//! PROFILE-3, PROFILE-5). The avatar has its own routes (`avatars`).

use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use cms_kernel::models::{Permission, Role, SiteRole, User, role::SUPER_ROLE};
use cms_kernel::support::{content_cache, sites};

use crate::models::{MAX_LINKS, Profile, ProfileLink, as_handle, handle_problem, is_plain};

pub async fn edit(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let profile = Profile::of(user.id).await?;
    let form = match &profile {
        Some(profile) => json!({
            "handle": profile.handle,
            "display_name": profile.display_name,
            "bio": profile.bio,
            "links": profile.link_list(),
            "public": profile.public,
            "searchable": profile.searchable,
        }),
        None => json!({
            "handle": suggested_handle(&user.name),
            "display_name": user.name.chars().take(60).collect::<String>(),
            "bio": "",
            "links": [],
            "public": false,
            "searchable": false,
        }),
    };

    Ok(inertia::render(
        "settings/PublicProfile",
        props! {
            "profile" => form,
            "avatarUrl" => profile.as_ref().and_then(Profile::avatar_url),
            "url" => profile.as_ref().filter(|profile| profile.is_shown()).map(Profile::url),
            "hidden" => profile.as_ref().is_some_and(|profile| profile.hidden_at.is_some()),
            // A picture needs a saved profile to belong to, on or off.
            "saved" => profile.is_some(),
            "maxLinks" => MAX_LINKS,
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct ProfileForm {
    #[validate(required, max_length(30))]
    pub handle: String,
    #[validate(required, max_length(60))]
    pub display_name: String,
    #[serde(default)]
    #[validate(max_length(600))]
    pub bio: Option<String>,
    /// The links' labels and addresses, in order: the form sends them side by side.
    #[serde(default)]
    pub link_labels: Vec<Option<String>>,
    #[serde(default)]
    pub link_urls: Vec<Option<String>>,
    #[serde(default)]
    pub public: bool,
    #[serde(default)]
    pub searchable: bool,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<ProfileForm>,
) -> laravel::Result<Redirect> {
    let handle = input.handle.trim().to_lowercase();
    if let Some(problem) = handle_problem(&handle) {
        invalid!(handle => problem);
    }
    let display_name = input.display_name.trim().to_owned();
    if display_name.is_empty() || !is_plain(&display_name, false) {
        invalid!(display_name => "Use letters, digits and punctuation in your name.");
    }
    let staff = staff_names(user.id).await?;
    if staff.iter().any(|name| as_handle(name) == handle) {
        invalid!(handle => "That handle is reserved.");
    }
    if staff.iter().any(|name| name.trim().eq_ignore_ascii_case(&display_name)) {
        invalid!(display_name => "That name belongs to a member of staff.");
    }
    let taken = Profile::on_site()
        .filter(Profile::handle.eq(handle.clone()))
        .filter(Profile::user_id.ne(user.id))
        .exists()
        .await?;
    if taken {
        invalid!(handle => "That handle is taken.");
    }
    let links = links(&input.link_labels, &input.link_urls)?;
    let bio = input.bio.as_deref().unwrap_or_default().trim().to_owned();
    if !is_plain(&bio, true) {
        invalid!(bio => "Use plain text: letters, digits, punctuation and line breaks.");
    }
    // Only someone shown can be found: a profile that's off is never listed.
    let searchable = input.public && input.searchable;

    let existing = Profile::of(user.id).await?;
    // The sitemap lists findable profiles: it's built again when one comes, goes or changes name.
    if searchable || existing.as_ref().is_some_and(|profile| profile.searchable) {
        content_cache::changed().await?;
    }
    match existing {
        Some(mut profile) => {
            update!(profile {
                handle: handle,
                display_name: display_name,
                bio: bio,
                links: links,
                public: input.public,
                searchable: searchable,
            })
            .await?;
        }
        None => {
            create!(Profile {
                user_id: user.id,
                handle: handle,
                display_name: display_name,
                bio: bio,
                links: links,
                public: input.public,
                searchable: searchable,
            })
            .await?;
        }
    }

    Ok(Redirect::back().with("status", "Profile saved."))
}

/// The links as stored: trimmed, at most `MAX_LINKS`, each an `http(s)` address (PROFILE-3).
fn links(labels: &[Option<String>], urls: &[Option<String>]) -> laravel::Result<String> {
    if urls.len() > MAX_LINKS || labels.len() > MAX_LINKS {
        invalid!(links => "A profile has at most five links.");
    }
    let links: Vec<ProfileLink> = urls
        .iter()
        .enumerate()
        .map(|(at, url)| ProfileLink {
            label: labels
                .get(at)
                .and_then(Option::as_deref)
                .unwrap_or_default()
                .trim()
                .to_owned(),
            url: url.as_deref().unwrap_or_default().trim().to_owned(),
        })
        .filter(|link| !link.url.is_empty())
        .collect();
    if links.len() > MAX_LINKS {
        invalid!(links => "A profile has at most five links.");
    }
    for link in &links {
        let web = url::Url::parse(&link.url)
            .is_ok_and(|url| matches!(url.scheme(), "http" | "https") && url.host_str().is_some());
        if !web || link.url.chars().count() > 300 {
            invalid!(links => "Links are web addresses starting with https:// or http://.");
        }
        if link.label.chars().count() > 40 || !is_plain(&link.label, false) {
            invalid!(links => "A link's label is plain text of at most 40 characters.");
        }
    }
    Ok(serde_json::to_string(&links)?)
}

/// A first handle from the member's name, which they may change.
fn suggested_handle(name: &str) -> String {
    let handle: String = as_handle(name)
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .take(30)
        .collect();
    match handle_problem(&handle) {
        None => handle,
        Some(_) => String::new(),
    }
}

/// The names of the current site's staff other than `except`, which members may not take (PROFILE-2).
async fn staff_names(except: u64) -> laravel::Result<Vec<String>> {
    let roles: Vec<String> = Role::query()
        .get()
        .await?
        .into_iter()
        .filter(|role| role.key == SUPER_ROLE || role.permission_set().contains(&Permission::AdminAccess))
        .map(|role| role.key)
        .collect();
    let mut ids: Vec<u64> = SiteRole::query()
        .filter(SiteRole::site_id.eq(sites::current_id()))
        .filter(SiteRole::role.is_in(roles.clone()))
        .get()
        .await?
        .into_iter()
        .map(|own| own.user_id)
        .collect();
    let everywhere = User::query().filter(User::role.is_in(roles)).get().await?;
    ids.extend(everywhere.iter().map(|user| user.id));
    ids.retain(|id| *id != except);
    let staff = User::query().filter(User::id.is_in(ids)).get().await?;
    Ok(staff.into_iter().map(|user| user.name).collect())
}
