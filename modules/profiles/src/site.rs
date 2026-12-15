//! `/people/{handle}`: a member's public profile, while it's on and not hidden (PROFILE-1), with what
//! other modules add to it (`Module::profile_section`).

use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;
use ts_rs::TS;

use cms_kernel::models::User;
use cms_kernel::modules::profile_sections::{self, ProfileItem};
use cms_kernel::support::seo;

use crate::models::{Profile, ProfileLink};

/// A profile as visitors see it.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "PublicProfile")]
pub struct PublicProfile {
    pub id: u64,
    pub handle: String,
    pub display_name: String,
    pub bio: String,
    pub links: Vec<ProfileLink>,
    pub avatar_url: Option<String>,
    #[ts(type = "string")]
    pub joined_at: laravel::time::Timestamp,
}

/// Another module's part of the profile, under its name.
#[derive(Serialize, TS)]
#[ts(export, rename = "PublicProfileSection")]
pub struct Section {
    pub module: &'static str,
    pub title: String,
    pub items: Vec<ProfileItem>,
}

pub async fn show(auth: Auth<User>, Params(handle): Params<String>) -> laravel::Result<Page> {
    let (profile, user) = Profile::shown(&handle).await?.ok_or_else(|| laravel::abort(404))?;

    let first_line = profile
        .bio
        .lines()
        .find(|line| !line.trim().is_empty())
        .map(str::to_owned);
    seo::describe(&profile.display_name, first_line.as_deref()).await?;
    let profile_searchable = profile.searchable;
    if !profile_searchable {
        seo::hide_from_search();
    }
    // Members can't report themselves, so their own page has no Report link.
    let own = auth.user().await?.is_some_and(|viewer| viewer.id == user.id);
    let sections = profile_sections::of(&user)
        .await?
        .into_iter()
        .map(|(module, section)| Section {
            module,
            title: section.title,
            items: section.items,
        })
        .collect::<Vec<_>>();

    Ok(inertia::render(
        "profiles/Show",
        props! {
            "profile" => PublicProfile {
                id: profile.id,
                avatar_url: profile.avatar_url(),
                links: profile.link_list(),
                handle: profile.handle,
                display_name: profile.display_name,
                bio: profile.bio,
                joined_at: user.created_at,
            },
            sections,
            own,
            // The layout writes the head again in the browser, so it needs these as well.
            "description" => first_line,
            "noindex" => !profile_searchable,
        },
    ))
}
