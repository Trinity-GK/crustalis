use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;

use crate::guard::TOKEN_PREFIX;
use crate::models::PersonalAccessToken;
use crate::scopes;
use crate::settings::ApiSettings;
use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;
use cms_kernel::support::{fingerprint, i18n, sites};

#[laravel::input]
#[validate(authenticated)]
pub struct NewToken {
    #[validate(required, max_length(100))]
    name: String,
    /// Checked against the scopes offered to them on this site (`scopes::offered_to`).
    #[serde(default)]
    #[validate(max_items(50), each(max_length(64)))]
    abilities: Vec<String>,
    /// Days until the token expires; empty means it never does, which tokens that write can't.
    #[validate(min_value(1), max_value(365))]
    expires_in_days: Option<i64>,
}

/// A message in the request's language with its `:placeholders` filled.
pub fn say(text: &str, values: &[(&str, &str)]) -> String {
    i18n::translate_with(&i18n::current(), text, values)
}

/// Their tokens on this site, including any made before tokens were bound to a site.
pub fn on_this_site(user: &User) -> laravel::db::Builder<PersonalAccessToken> {
    PersonalAccessToken::query()
        .filter(PersonalAccessToken::user_id.eq(user.id))
        .filter(PersonalAccessToken::site_id.eq(Some(sites::current_id())) | PersonalAccessToken::site_id.is_null())
}

pub async fn index(Authenticated(user): Authenticated<User>, session: Session) -> laravel::Result<Page> {
    let tokens = on_this_site(&user)
        .order_by(PersonalAccessToken::id.desc())
        .get()
        .await?;
    let settings = ApiSettings::of_site().await?;
    let created: Option<String> = session.pull("api_token_created");

    Ok(inertia::render(
        "settings/ApiTokens",
        props! {
            tokens,
            "scopes" => scopes::offered_to(&user, &settings).await?,
            "maxDays" => settings.max_days,
            "apps" => crate::connected_apps::of(&user).await?,
            "createdToken" => created,
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(input): Valid<NewToken>,
) -> laravel::Result<Redirect> {
    // A token outlives the session, so a password alone mustn't get one: staff owe their second factor first.
    laravel::abort_if(user.owes_two_factor().await?, 403)?;
    let settings = ApiSettings::of_site().await?;
    let count = on_this_site(&user).count().await?;
    if count >= settings.max_tokens.max(0) as u64 {
        let count = settings.max_tokens.to_string();
        invalid!(name => say("You can have at most :count tokens on this site. Revoke one first.", &[("count", &count)]));
    }

    let offered = scopes::offered_to(&user, &settings).await?;
    let mut abilities: Vec<String> = Vec::new();
    for ability in &input.abilities {
        if !offered.iter().any(|scope| scope.key == ability) {
            invalid!(abilities => say("You can't give a token the :scope scope on this site.", &[("scope", ability)]));
        }
        if !abilities.contains(ability) {
            abilities.push(ability.clone());
        }
    }
    if abilities.is_empty() {
        abilities.push("profile:read".to_owned());
    }

    let writes = abilities.iter().any(|ability| !ability.ends_with(":read"));
    if writes {
        match input.expires_in_days {
            None => invalid!(expires_in_days => "A token that can write must expire."),
            Some(days) if days > settings.max_days => {
                let most = settings.max_days.to_string();
                invalid!(expires_in_days => say("A token that can write lasts at most :days days on this site.", &[("days", &most)]))
            }
            Some(_) => {}
        }
    }

    let token = format!("{TOKEN_PREFIX}{}", laravel::str::random(40));
    let expires_at: Option<Timestamp> = input
        .expires_in_days
        .map(|days| laravel::now().plus(days.days()).timestamp());

    let record = create!(PersonalAccessToken {
        user_id: user.id,
        site_id: Some(sites::current_id()),
        name: &input.name,
        token_hash: fingerprint::sha256(&token),
        prefix: token.chars().take(10).collect::<String>(),
        abilities: serde_json::to_string(&abilities)?,
        expires_at,
    })
    .await?;

    // Shown once, right after creation; only the hash is stored...
    session.flash("api_token_created", token);

    Entry::new("api_token.created", format!("Created API token “{}”", record.name))
        .by(user.id)
        .on("token", record.id)
        .with(serde_json::json!({ "abilities": abilities, "expires_at": record.expires_at }))
        .record()
        .await;

    Ok(Redirect::back().with("status", "Token created. Copy it now; it won't be shown again."))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    token: PersonalAccessToken,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(token.user_id == user.id, 404)?;

    let (id, name) = (token.id, token.name.clone());
    token.delete().await?;

    Entry::new("api_token.revoked", format!("Revoked API token “{name}”"))
        .by(user.id)
        .on("token", id)
        .record()
        .await;

    Ok(Redirect::back().with("status", "Token revoked."))
}
