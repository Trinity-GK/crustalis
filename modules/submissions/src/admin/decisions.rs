//! `POST /admin/submissions/{submission}/decision`: approve an entry, or send it back with a reason.

use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::invalid;

use cms_kernel::models::User;

use crate::decisions;
use crate::models::Submission;

#[laravel::input]
#[validate(authenticated)]
pub struct Decision {
    /// `approve` or `return`.
    #[validate(required, max_length(10))]
    pub decision: String,
    #[validate(max_length(1000))]
    pub reason: Option<String>,
    /// The entry's version staff looked at (`decisions::version`), for approving.
    #[validate(max_length(64))]
    pub version: Option<String>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(input): Valid<Decision>,
) -> laravel::Result<Redirect> {
    let submission = Submission::on_site()
        .find(id)
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    match input.decision.as_str() {
        "approve" => {
            decisions::approve(&user, submission, input.version.as_deref().unwrap_or_default()).await?;
            inertia::flash("toast", "Approved: the entry is live.")?;
        }
        "return" => {
            decisions::send_back(&user, submission, input.reason.as_deref().unwrap_or_default()).await?;
            inertia::flash("toast", "Sent back to its member.")?;
        }
        _ => invalid!(decision => "Approve the entry or send it back."),
    }

    Ok(Redirect::back())
}
