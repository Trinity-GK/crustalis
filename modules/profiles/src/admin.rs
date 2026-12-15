//! Admin → Profiles: staff find their site's profiles and hide or show them (PROFILE-6).

use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use serde::Serialize;
use serde_json::json;
use ts_rs::TS;

use cms_kernel::models::User;
use cms_kernel::notices::{self, Audience, Notice};
use cms_kernel::support::audit::Entry;
use cms_kernel::support::content_cache;
use cms_kernel::support::queries::escape_like;
use cms_kernel::support::seo;
use cms_kernel::support::sites;

use crate::VISIBILITY_NOTICE;
use crate::models::Profile;

#[laravel::query]
pub struct ProfileFilters {
    #[default]
    search: String,
    /// `hidden` for the hidden ones; anything else lists them all.
    #[default]
    status: String,
}

/// A profile as staff see it in the list.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "ManagedProfile")]
pub struct Row {
    pub id: u64,
    pub handle: String,
    pub display_name: String,
    pub member: String,
    pub avatar_url: Option<String>,
    pub public: bool,
    pub hidden: bool,
    /// On the public site, while visitors can see it.
    pub url: Option<String>,
}

pub async fn index(Query(filters): Query<ProfileFilters>) -> laravel::Result<Page> {
    let mut query = Profile::on_site();
    if filters.status == "hidden" {
        query = query.filter(Profile::hidden_at.is_not_null());
    }
    let search = filters.search.trim().to_lowercase();
    if !search.is_empty() {
        let pattern = format!("%{}%", escape_like(&search));
        query = query.filter(Profile::handle.like(pattern.clone()) | Profile::display_name.like(pattern));
    }
    let page = query
        .order_by(Profile::id.desc())
        .paginate(30)
        .await?
        .with_query_string();

    let members = User::find_many(page.items().iter().map(|profile| profile.user_id).collect::<Vec<_>>()).await?;
    let profiles = page.map(|profile| {
        let member = members
            .iter()
            .find(|member| member.id == profile.user_id)
            .map_or_else(String::new, |member| format!("{} <{}>", member.name, member.email));
        let suspended = members
            .iter()
            .any(|member| member.id == profile.user_id && member.is_suspended());
        Row {
            id: profile.id,
            avatar_url: profile.avatar_url(),
            url: (profile.is_shown() && !suspended).then(|| format!("{}{}", seo::site_base(), profile.url())),
            hidden: profile.hidden_at.is_some(),
            public: profile.public,
            handle: profile.handle,
            display_name: profile.display_name,
            member,
        }
    });
    let hidden = Profile::on_site()
        .filter(Profile::hidden_at.is_not_null())
        .count()
        .await?;

    Ok(inertia::render(
        "admin/profiles/Index",
        props! {
            profiles,
            "hidden" => hidden,
            "filters" => json!({ "search": search, "status": filters.status }),
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Visibility {
    #[serde(default)]
    pub hidden: bool,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(input): Valid<Visibility>,
) -> laravel::Result<Redirect> {
    let profile = Profile::on_site().find(id).await?.ok_or_else(|| laravel::abort(404))?;
    set_hidden(&user, profile, input.hidden).await?;
    inertia::flash(
        "toast",
        if input.hidden {
            "Profile hidden."
        } else {
            "Profile shown again."
        },
    )?;

    Ok(Redirect::back())
}

/// Hides or shows `profile` and records who did it. Shared with reports and the AI tools.
pub async fn set_hidden(staff: &User, mut profile: Profile, hidden: bool) -> laravel::Result<()> {
    if profile.hidden_at.is_some() == hidden {
        return Ok(());
    }
    let (event, description) = match hidden {
        true => ("profile.hidden", format!("Hid the profile @{}", profile.handle)),
        false => ("profile.shown", format!("Showed the profile @{} again", profile.handle)),
    };
    update!(profile {
        hidden_at: hidden.then(|| laravel::now().timestamp()),
        hidden_by: hidden.then_some(staff.id),
    })
    .await?;
    Entry::new(event, description)
        .by(staff.id)
        .on("profile", profile.id)
        .record()
        .await;
    if profile.searchable {
        content_cache::changed().await?;
    }
    let message = match hidden {
        true => "Staff hid your public profile. Nobody else can see it until they show it again.",
        false => "Staff showed your public profile again.",
    };
    notices::send(
        Notice::new(VISIBILITY_NOTICE, Audience::User(profile.user_id), message).link(format!(
            "{}/settings/public-profile",
            sites::url_of(profile.site_id).await?
        )),
    )
    .await;
    Ok(())
}
