//! Members post entries of content types staff open to them (docs/features/submissions.md): a
//! member writes one under `/submissions` (`entries`, `pictures`), it goes live or waits for review,
//! and staff approve it or send it back under Admin → Submissions (`admin`, `decisions`). An entry is
//! an item of its type, so the site shows it as any other. Off with `SUBMISSIONS_ENABLED=false`.

pub mod admin;
pub mod decisions;
pub mod entries;
pub mod fields;
pub mod listeners;
pub mod models;
pub mod pictures;
mod profile;
mod reports;
mod showcase;
mod tools;

use laravel::auth::Authenticate;
use laravel::config::{Config, Section};
use laravel::http::middleware::{LimitBody, Throttle};
use laravel::prelude::*;
use serde_json::json;

use cms_kernel::config::cms::AppRole;
use cms_kernel::http::middleware::{
    forbid_while_impersonating, require_permission, require_staff_two_factor, require_verified_email,
};
use cms_kernel::models::{Permission, User};
use cms_kernel::modules::{AccountHooks, Extensions, Module, Reportable, SectionFuture, SeedHooks, Task};
use cms_kernel::notices::Kind;
use cms_kernel::support::i18n::Bundle;
use cms_module_media::models::Media;
use cms_module_pages::hooks::PageHooks;
use cms_module_pages::models::Page as Item;

use crate::models::{Submission, SubmissionPicture};

pub static MODULE: Submissions = Submissions;

pub struct Submissions;

/// Staff need this for Admin → Submissions; grant it in Admin → Roles (admins hold it already).
/// Approving also needs permission to publish the entry's type.
pub const MANAGE: Permission = Permission::Module("submissions.manage");

/// Tells staff an entry is waiting for review.
pub const WAITING_NOTICE: &str = "submissions.waiting";
/// Tells a member staff approved their entry, sent it back or took it down.
pub const DECIDED_NOTICE: &str = "submissions.decided";

const NOTICES: &[Kind] = &[
    Kind::new(WAITING_NOTICE, "Members' entries waiting for review"),
    Kind::new(DECIDED_NOTICE, "Staff approving or sending back my entries"),
];

#[derive(Debug, Clone, Section)]
pub struct SubmissionsConfig {
    /// Whether members may post entries, and staff see Admin → Submissions.
    #[env("SUBMISSIONS_ENABLED", default = true)]
    pub enabled: bool,
}

impl Module for Submissions {
    fn name(&self) -> &'static str {
        "submissions"
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<SubmissionsConfig>().enabled
    }

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn AccountHooks>(self);
        extensions.add::<dyn SeedHooks>(self);
        extensions.add::<dyn PageHooks>(self);
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_site() {
            // Like the kernel's account pages, not while staff view the site as this member.
            route
                .prefix("/submissions")
                .middleware((Authenticate, forbid_while_impersonating, require_verified_email))
                .group(|route| {
                    route.get("/", entries::index);
                    route.get("/create", entries::create);
                    route
                        .post("/", entries::store)
                        .middleware(Throttle::per_minute(10).bucket("submissions"));
                    route.get("/{submission}/edit", entries::edit);
                    route
                        .put("/{submission}", entries::update)
                        .middleware(Throttle::per_minute(10).bucket("submissions"));
                    route
                        .delete("/{submission}", entries::destroy)
                        .middleware(Throttle::per_minute(10).bucket("submissions"));
                    route.post("/pictures", pictures::store).middleware((
                        Throttle::per_minute(10).bucket("submission-pictures"),
                        LimitBody::bytes(6 * 1024 * 1024),
                    ));
                    route
                        .delete("/pictures/{picture}", pictures::destroy)
                        .middleware(Throttle::per_minute(10).bucket("submission-pictures"));
                });
        }
        if role.serves_admin() {
            route
                .prefix("/admin/submissions")
                .middleware((
                    Authenticate,
                    require_permission(Permission::AdminAccess),
                    require_permission(MANAGE),
                    require_verified_email,
                    require_staff_two_factor,
                ))
                .group(|route| {
                    route.get("/", admin::index);
                    route.get("/types", admin::types::index);
                    route.put("/types/{type}", admin::types::update);
                    route.get("/{submission}", admin::show);
                    route.post("/{submission}/decision", admin::decisions::store);
                });
        }
    }

    fn permissions(&self) -> &'static [(Permission, &'static str)] {
        &[(MANAGE, "Review members' entries")]
    }

    fn notices(&self) -> &'static [Kind] {
        NOTICES
    }

    fn tools(&self) -> &'static [cms_kernel::tools::Tool] {
        tools::TOOLS
    }

    /// Members may report entries; the reports module takes the reports, when it runs.
    fn reportable(&self) -> Option<&'static dyn Reportable> {
        Some(&reports::Entries)
    }

    /// Their live entries, on their public profile.
    fn profile_section<'a>(&'a self, user: &'a User) -> cms_kernel::modules::ProfileSectionFuture<'a> {
        Box::pin(profile::section(user))
    }

    /// The site's account pages list Submissions, and the admin's sidebar Admin → Submissions, while
    /// this runs.
    fn props(&self, _bundle: Bundle) -> Option<serde_json::Value> {
        Some(json!({ "enabled": laravel::config().section::<SubmissionsConfig>().enabled }))
    }
}

impl AccountHooks for Submissions {
    /// Their entries on each site, with what staff said about them, and their pictures.
    fn personal_data<'a>(&'a self, user: &'a User) -> SectionFuture<'a> {
        Box::pin(async move {
            let submissions = Submission::query()
                .filter(Submission::user_id.eq(user.id))
                .get()
                .await?;
            let pictures = SubmissionPicture::query()
                .filter(SubmissionPicture::user_id.eq(user.id))
                .get()
                .await?;
            if submissions.is_empty() && pictures.is_empty() {
                return Ok(None);
            }
            let items = Item::query()
                .filter(Item::id.is_in(submissions.iter().map(|row| row.page_id).collect::<Vec<_>>()))
                .get()
                .await?;
            let files = Media::query()
                .filter(Media::id.is_in(pictures.iter().map(|row| row.media_id).collect::<Vec<_>>()))
                .get()
                .await?;
            Ok(Some(json!({
                "entries": submissions
                    .iter()
                    .filter_map(|submission| {
                        let item = items.iter().find(|item| item.id == submission.page_id)?;
                        Some(entries::export(submission, item))
                    })
                    .collect::<Vec<_>>(),
                "pictures": files
                    .iter()
                    .map(|file| json!({
                        "site_id": file.site_id,
                        "name": file.original_name,
                        "url": file.urls().original,
                        "uploaded_at": file.created_at,
                    }))
                    .collect::<Vec<_>>(),
            })))
        })
    }

    /// Deletes their entries and pictures, on every site (SUBMIT-8).
    fn forget<'a>(&'a self, user: &'a User) -> Task<'a> {
        Box::pin(async move {
            // One query each, as a model's own delete refuses another site's row.
            let page_ids: Vec<u64> = Submission::query()
                .filter(Submission::user_id.eq(user.id))
                .get()
                .await?
                .iter()
                .map(|submission| submission.page_id)
                .collect();
            if !page_ids.is_empty() {
                Item::query().filter(Item::id.is_in(page_ids)).delete().await?;
                cms_kernel::support::content_cache::changed().await?;
            }
            let media_ids: Vec<u64> = SubmissionPicture::query()
                .filter(SubmissionPicture::user_id.eq(user.id))
                .get()
                .await?
                .iter()
                .map(|picture| picture.media_id)
                .collect();
            for media in Media::query().filter(Media::id.is_in(media_ids)).get().await? {
                pictures::remove(&media).await?;
            }
            Ok(())
        })
    }
}

impl SeedHooks for Submissions {
    /// Posts open to members with review, and a few members' entries in each state.
    fn showcase(&self) -> Task<'_> {
        Box::pin(showcase::fill())
    }
}

impl PageHooks for Submissions {
    /// Under a member's entry: who wrote it (a member, not staff) and the report button.
    fn page_section<'a>(&'a self, page: &'a Item) -> SectionFuture<'a> {
        Box::pin(async move {
            Ok(Submission::of_page(page.id)
                .await?
                .map(|submission| json!({ "id": submission.id })))
        })
    }

    /// In the content editor of a member's entry, for staff who review them: whose it is, where it
    /// stands and a link to review it.
    fn editor_panel<'a>(&'a self, page: &'a Item, user: &'a User) -> SectionFuture<'a> {
        Box::pin(async move {
            if !user.can_do(MANAGE).await? {
                return Ok(None);
            }
            let Some(submission) = Submission::of_page(page.id).await? else {
                return Ok(None);
            };
            let member = User::find(submission.user_id).await?;
            Ok(Some(json!({
                "id": submission.id,
                "state": submission.state,
                "reason": submission.reason,
                "member": member.map(|member| member.name),
            })))
        })
    }
}
