//! Third-party scripts (Settings permission): analytics and marketing scripts the site loads for
//! visitors who agree in the consent banner. See `support::consent`.

use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{CATEGORIES as SCRIPT_CATEGORIES, ThirdPartyScript};
use cms_kernel::http::precognition::Form;
use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;
use cms_kernel::support::content_cache;
use cms_kernel::support::public_urls::{PublicHttpsUrl, check_url};

#[laravel::input]
#[validate(authenticated)]
pub struct ScriptInput {
    #[validate(required, max_length(100))]
    name: String,
    #[validate(bail, required, max_length(2048), PublicHttpsUrl)]
    address: String,
    #[validate(required, one_of("analytics", "marketing"))]
    category: String,
    /// Other https origins it sends data to, separated by spaces or new lines.
    #[validate(max_length(1000))]
    connect_origins: Option<String>,
    #[serde(default = "enabled")]
    active: bool,
}

fn enabled() -> bool {
    true
}

pub async fn index() -> laravel::Result<Page> {
    let scripts = ThirdPartyScript::on_site().order_by(ThirdPartyScript::id).get().await?;

    Ok(inertia::render("admin/scripts/Index", props! { scripts }))
}

pub async fn create() -> laravel::Result<Page> {
    Ok(inertia::render(
        "admin/scripts/Form",
        props! { "script" => None::<ThirdPartyScript>, "categories" => SCRIPT_CATEGORIES },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Form(input): Form<ScriptInput>,
) -> laravel::Result<Redirect> {
    let connect_origins = origins(input.connect_origins.as_deref())?;

    let script = create!(ThirdPartyScript {
        name: input.name.trim(),
        url: input.address.trim(),
        category: &input.category,
        connect_origins: connect_origins,
        active: input.active,
    })
    .await?;
    content_cache::changed().await?;

    Entry::new("script.created", format!("Added script “{}”", script.name))
        .by(user.id)
        .on("third_party_script", script.id)
        .record()
        .await;

    inertia::flash("toast", "Script added. Visitors are asked before it loads.")?;

    Ok(redirect!(index))
}

pub async fn edit(script: ThirdPartyScript) -> laravel::Result<Page> {
    Ok(inertia::render(
        "admin/scripts/Form",
        props! { script, "categories" => SCRIPT_CATEGORIES },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut script: ThirdPartyScript,
    Form(input): Form<ScriptInput>,
) -> laravel::Result<Redirect> {
    let connect_origins = origins(input.connect_origins.as_deref())?;

    update!(script {
        name: input.name.trim(),
        url: input.address.trim(),
        category: &input.category,
        connect_origins: connect_origins,
        active: input.active,
    })
    .await?;
    content_cache::changed().await?;

    Entry::new("script.updated", format!("Changed script “{}”", script.name))
        .by(user.id)
        .on("third_party_script", script.id)
        .record()
        .await;

    inertia::flash("toast", "Script saved.")?;

    Ok(redirect!(index))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, script: ThirdPartyScript) -> laravel::Result<Redirect> {
    let (id, name) = (script.id, script.name.clone());
    script.delete().await?;
    content_cache::changed().await?;

    Entry::new("script.deleted", format!("Removed script “{name}”"))
        .by(user.id)
        .on("third_party_script", id)
        .record()
        .await;

    inertia::flash("toast", "Script removed.")?;

    Ok(redirect!(index))
}

/// The origins as `https://host` values joined by spaces, refusing anything else.
fn origins(raw: Option<&str>) -> laravel::Result<String> {
    let mut origins = Vec::new();

    for value in raw.unwrap_or_default().split_whitespace().take(20) {
        let origin = crate::consent::origin(value).filter(|_| check_url(value).is_ok());
        match origin {
            Some(origin) if value.trim_end_matches('/') == origin => origins.push(origin),
            _ => invalid!(connect_origins => "Enter https origins like https://stats.example.com, one per line."),
        }
    }

    Ok(origins.join(" "))
}
