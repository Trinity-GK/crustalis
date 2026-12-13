//! Admin → System → Flags (`feature_flags.manage`): the site's flags and experiments.

pub mod experiments;
pub mod flags;
pub mod winners;

use laravel::inertia::{self, Page, props};

use crate::models::{Experiment, FeatureFlag};

pub async fn index() -> laravel::Result<Page> {
    let flags = FeatureFlag::on_site().order_by(FeatureFlag::key).get().await?;
    let experiments = Experiment::on_site().order_by(Experiment::id.desc()).get().await?;

    Ok(inertia::render(
        "admin/feature_flags/Index",
        props! { flags, experiments },
    ))
}
