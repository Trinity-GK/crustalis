//! Members report what they see on the site: `POST /reports`, from the report button
//! (resources/js/site/components/ReportButton.vue) next to whatever a module lets them report.

use laravel::model::create;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::invalid;

use cms_kernel::models::User;
use cms_kernel::modules::reportable;
use cms_kernel::notices::{self, Audience, Notice};

use crate::models::Report;
use crate::{MANAGE, NEW_REPORT};

/// How many reports a person may send in an hour (REPORT-3).
const HOURLY: Limit = Limit::per_hour(10);

#[laravel::input]
#[validate(authenticated)]
pub struct NewReport {
    #[validate(required, max_length(64))]
    module: String,
    #[validate(required, max_length(64))]
    kind: String,
    #[validate(required)]
    subject_id: u64,
    #[validate(required, one_of("spam", "abuse", "private", "illegal", "other"))]
    reason: String,
    #[serde(default)]
    #[validate(max_length(1000))]
    note: Option<String>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<NewReport>,
) -> laravel::Result<Redirect> {
    rate_limit::attempt(&format!("reports:{}", user.id), HOURLY).await??;
    let subject = match reportable::find(&input.module, &input.kind) {
        Some(reportable) => reportable.subject(&input.kind, input.subject_id, Some(&user)).await?,
        None => None,
    };
    let Some(subject) = subject else {
        return Err(laravel::abort(404));
    };
    if subject.author_id == Some(user.id) {
        invalid!(subject_id => "You can't report what you wrote yourself.");
    }

    // One report per person per subject (REPORT-2): another looks the same and changes nothing.
    if !reported(&input, user.id).await? {
        // Staff hear of each thing once while it waits, not of every report of it.
        let waiting = Report::open_on(&input.module, &input.kind, input.subject_id)
            .exists()
            .await?;
        let made = create!(Report {
            module: input.module.clone(),
            kind: input.kind.clone(),
            subject_id: input.subject_id,
            reporter_id: user.id,
            reason: input.reason.clone(),
            note: input.note.as_deref().unwrap_or_default().trim().to_owned(),
        })
        .await;
        // Two at once: the unique index keeps one, and the other is the same report.
        if let Err(error) = made {
            return match reported(&input, user.id).await? {
                true => thanks(),
                false => Err(error),
            };
        }
        if !waiting {
            notices::send(
                Notice::new(NEW_REPORT, Audience::Permission(MANAGE), "New report: :title")
                    .with("title", subject.title)
                    .link("/admin/reports"),
            )
            .await;
        }
    }
    thanks()
}

async fn reported(input: &NewReport, reporter_id: u64) -> laravel::Result<bool> {
    Report::on_site()
        .filter(Report::module.eq(input.module.clone()))
        .filter(Report::kind.eq(input.kind.clone()))
        .filter(Report::subject_id.eq(input.subject_id))
        .filter(Report::reporter_id.eq(reporter_id))
        .exists()
        .await
}

fn thanks() -> laravel::Result<Redirect> {
    laravel::inertia::flash("toast", "Thanks. Staff will look at your report.")?;
    Ok(Redirect::back())
}
