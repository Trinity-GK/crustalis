use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;
use ts_rs::TS;

use crate::flags::changed;
use crate::models::FeatureFlag;
use cms_kernel::models::{Role, User};
use cms_kernel::support::audit::Entry;

#[laravel::input]
#[validate(authenticated)]
pub struct FlagInput {
    #[validate(bail, required, max_length(64), regex(r"\A[a-z0-9][a-z0-9_-]*\z").message("Use lowercase letters, numbers, - and _."))]
    key: String,
    #[serde(default)]
    #[validate(max_length(255))]
    description: String,
    #[validate(required, one_of("off", "on", "some"))]
    state: String,
    #[serde(default)]
    #[validate(max_items(20), each(max_length(40)))]
    roles: Vec<String>,
    #[serde(default)]
    #[validate(between(0, 100))]
    percent: i32,
}

/// A role the form offers.
#[derive(Serialize, TS)]
#[ts(export, rename = "FlagRoleOption")]
pub struct RoleOption {
    pub value: String,
    pub label: String,
}

async fn roles() -> laravel::Result<Vec<RoleOption>> {
    Ok(Role::query()
        .order_by(Role::id)
        .get()
        .await?
        .into_iter()
        .map(|role| RoleOption {
            value: role.key,
            label: role.name,
        })
        .collect())
}

pub async fn create() -> laravel::Result<Page> {
    Ok(inertia::render(
        "admin/feature_flags/FlagForm",
        props! { "flag" => None::<FeatureFlag>, "roles" => roles().await? },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<FlagInput>,
) -> laravel::Result<Redirect> {
    taken(&input.key, None).await?;
    let flag = create!(FeatureFlag {
        key: &input.key,
        description: input.description.trim(),
        state: &input.state,
        roles: input.roles.join(","),
        percent: input.percent,
    })
    .await?;
    changed().await?;
    record(
        &user,
        "feature_flag.created",
        format!("Added flag “{}” ({})", flag.key, flag.state),
        flag.id,
    )
    .await;

    inertia::flash("toast", "Flag added.")?;
    Ok(redirect!(super::index))
}

pub async fn edit(flag: FeatureFlag) -> laravel::Result<Page> {
    Ok(inertia::render(
        "admin/feature_flags/FlagForm",
        props! { flag, "roles" => roles().await? },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut flag: FeatureFlag,
    Valid(input): Valid<FlagInput>,
) -> laravel::Result<Redirect> {
    taken(&input.key, Some(flag.id)).await?;
    update!(flag {
        key: &input.key,
        description: input.description.trim(),
        state: &input.state,
        roles: input.roles.join(","),
        percent: input.percent,
    })
    .await?;
    changed().await?;
    record(
        &user,
        "feature_flag.updated",
        format!("Changed flag “{}” ({})", flag.key, flag.state),
        flag.id,
    )
    .await;

    inertia::flash("toast", "Flag saved.")?;
    Ok(redirect!(super::index))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, flag: FeatureFlag) -> laravel::Result<Redirect> {
    let (id, key) = (flag.id, flag.key.clone());
    flag.delete().await?;
    changed().await?;
    record(&user, "feature_flag.deleted", format!("Removed flag “{key}”"), id).await;

    inertia::flash("toast", "Flag removed. Code that asks for it now gets off.")?;
    Ok(redirect!(super::index))
}

async fn taken(key: &str, except: Option<u64>) -> laravel::Result<()> {
    let existing = FeatureFlag::on_site().filter(FeatureFlag::key.eq(key)).first().await?;
    if existing.is_some_and(|flag| Some(flag.id) != except) {
        invalid!(key => "There’s a flag with this key already.");
    }
    Ok(())
}

async fn record(user: &User, event: &'static str, description: String, id: u64) {
    Entry::new(event, description)
        .by(user.id)
        .on("feature_flag", id)
        .record()
        .await;
}
