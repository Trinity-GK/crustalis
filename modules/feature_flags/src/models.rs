use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use ts_rs::TS;

/// A switch staff turn on for everyone, or for some: the roles listed and a share of visitors.
/// Code asks [`crate::active`]; the site's templates read `modules.feature_flags.flags`.
#[model(hooks)]
#[derive(TS)]
#[ts(export)]
pub struct FeatureFlag {
    pub id: u64,
    #[default]
    pub site_id: u64,
    pub key: String,
    pub description: String,
    /// `off`, `on` or `some`.
    pub state: String,
    /// Role keys, separated by commas, the flag is on for while `some`.
    pub roles: String,
    /// The share of visitors, 0 to 100, the flag is on for while `some`.
    pub percent: i32,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

cms_kernel::site_owned!(FeatureFlag);

pub const STATES: [&str; 3] = ["off", "on", "some"];

#[factory(FeatureFlag)]
pub struct FeatureFlagFactory;

impl FeatureFlagFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<FeatureFlag> {
        create!(FeatureFlag {
            key: "new-pricing",
            description: "",
            state: "off",
            roles: "",
            percent: 0,
        })
    }
}

/// An A/B test of the versions in the `experiment` blocks with its key. Visitors who agreed to
/// analytics, and signed-in people, each see one version, always the same; the others see the
/// first. Reaching the goal (a page's path) counts as a conversion.
#[model(hooks)]
#[derive(TS)]
#[ts(export)]
pub struct Experiment {
    pub id: u64,
    #[default]
    pub site_id: u64,
    pub key: String,
    pub name: String,
    pub goal: String,
    /// How many versions the block has, learned when it's first seen; 0 before.
    pub versions: i32,
    /// The version kept when the experiment ended, counted from 0.
    pub winner: Option<i32>,
    #[ts(type = "string | null")]
    pub ended_at: Option<Timestamp>,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

cms_kernel::site_owned!(Experiment);

#[factory(Experiment)]
pub struct ExperimentFactory;

impl ExperimentFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<Experiment> {
        create!(Experiment {
            key: "hero",
            name: "Hero headline",
            goal: "/contact",
            versions: 0,
        })
    }
}
