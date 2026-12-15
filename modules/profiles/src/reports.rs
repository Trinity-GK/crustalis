//! Profiles members may report (`Module::reportable`, PROFILE-7). Staff hide one from the reports
//! queue as they would under Admin → Profiles.

use cms_kernel::models::User;
use cms_kernel::modules::reportable::HIDE;
use cms_kernel::modules::{ReportAction, ReportKind, Reportable, Subject, SubjectFuture, Task};
use cms_kernel::support::i18n::trans;

use crate::admin::set_hidden;
use crate::models::Profile;

pub const PROFILE: &str = "profile";

const KINDS: &[ReportKind] = &[ReportKind {
    key: PROFILE,
    title: "Profile",
}];
const ACTIONS: &[ReportAction] = &[ReportAction {
    key: HIDE,
    title: "Hide the profile",
}];

pub struct Profiles;

impl Reportable for Profiles {
    fn kinds(&self) -> &'static [ReportKind] {
        KINDS
    }

    /// A profile on this site. Members may report it while others can see it.
    fn subject<'a>(&'a self, kind: &'a str, id: u64, reporter: Option<&'a User>) -> SubjectFuture<'a> {
        Box::pin(async move {
            if kind != PROFILE {
                return Ok(None);
            }
            let Some(profile) = Profile::on_site().find(id).await? else {
                return Ok(None);
            };
            let author = User::find(profile.user_id).await?;
            let shown = profile.is_shown() && author.as_ref().is_some_and(|author| !author.is_suspended());
            if reporter.is_some() && !shown {
                return Ok(None);
            }
            let mut excerpt = profile.bio.clone();
            for link in profile.link_list() {
                excerpt.push_str(&format!("\n{} {}", link.label, link.url));
            }
            Ok(Some(Subject {
                title: trans("Profile of :name (@:handle)")
                    .replace(":name", &profile.display_name)
                    .replace(":handle", &profile.handle),
                excerpt: excerpt.trim().to_owned(),
                url: shown.then(|| profile.url()),
                author_id: Some(profile.user_id),
            }))
        })
    }

    fn actions(&self, _kind: &str) -> &'static [ReportAction] {
        ACTIONS
    }

    fn act<'a>(&'a self, _kind: &'a str, id: u64, action: &'a str, staff: &'a User) -> Task<'a> {
        Box::pin(async move {
            let profile = Profile::on_site().find(id).await?.ok_or_else(|| laravel::abort(404))?;
            match action {
                HIDE => set_hidden(staff, profile, true).await,
                _ => Err(laravel::abort(422)),
            }
        })
    }
}
