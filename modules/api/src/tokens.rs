use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;

use crate::guard::TOKEN_PREFIX;
use crate::models::PersonalAccessToken;
use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;
use cms_kernel::support::fingerprint;

pub const ABILITIES: [&str; 2] = ["profile:read", "pages:read"];
pub const MAX_TOKENS: u64 = 10;

#[laravel::input]
#[validate(authenticated)]
pub struct NewToken {
    #[validate(required, max_length(100))]
    name: String,
    #[serde(default)]
    #[validate(max_items(2), each(one_of("profile:read", "pages:read")))]
    abilities: Vec<String>,
    /// Days until the token expires; empty means it never does.
    #[validate(min_value(1), max_value(365))]
    expires_in_days: Option<i64>,
}

pub async fn index(Authenticated(user): Authenticated<User>, session: Session) -> laravel::Result<Page> {
    let tokens = PersonalAccessToken::query()
        .filter(PersonalAccessToken::user_id.eq(user.id))
        .order_by(PersonalAccessToken::id.desc())
        .get()
        .await?;

    let created: Option<String> = session.pull("api_token_created");

    Ok(inertia::render(
        "settings/ApiTokens",
        props! { tokens, "abilities" => ABILITIES, "createdToken" => created },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(input): Valid<NewToken>,
) -> laravel::Result<Redirect> {
    let count = PersonalAccessToken::query()
        .filter(PersonalAccessToken::user_id.eq(user.id))
        .count()
        .await?;

    if count >= MAX_TOKENS {
        invalid!(name => format!("You can have at most {MAX_TOKENS} tokens. Revoke one first."));
    }

    let abilities = if input.abilities.is_empty() {
        vec!["profile:read".to_owned()]
    } else {
        input.abilities.clone()
    };
    let token = format!("{TOKEN_PREFIX}{}", laravel::str::random(40));
    let expires_at: Option<Timestamp> = input
        .expires_in_days
        .map(|days| laravel::now().plus(days.days()).timestamp());

    let record = create!(PersonalAccessToken {
        user_id: user.id,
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
        .with(serde_json::json!({ "abilities": abilities }))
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
