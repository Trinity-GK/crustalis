//! A staff member's own phone number, for notices by text. Saving a number texts it a code; the
//! number counts once the code comes back (`phone_verification`).

use hmac::{Hmac, KeyInit, Mac};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde_json::json;
use sha2::Sha256;

use cms_kernel::models::User;
use cms_kernel::support::texts::{self, Outcome, Text, normalize};

use crate::models::Phone;

/// How long a code works, in minutes.
pub const CODE_MINUTES: i64 = 15;
/// Wrong codes allowed before a new one is needed.
pub const TRIES: i64 = 5;

pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let phone = of(&user).await?;
    Ok(inertia::render(
        "admin/sms/Phone",
        props! {
            "phone" => phone.map(|phone| json!({
                "number": phone.masked(),
                "verified": phone.verified_at.is_some(),
            })),
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct NumberInput {
    #[validate(required, max_length(30))]
    number: String,
}

/// Saves the number unchecked and texts it a code.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<NumberInput>,
) -> laravel::Result<Redirect> {
    let Some(number) = normalize(&input.number) else {
        invalid!(number => "Enter the number with its country code, such as +31 6 1234 5678.");
    };
    let code = format!("{:06}", u32::from_le_bytes(random()) % 1_000_000);
    let now = laravel::now().timestamp();
    let hashed = hash(&code, &number);
    match of(&user).await? {
        Some(mut phone) => {
            update!(phone {
                number: number.as_str(),
                verified_at: None::<Timestamp>,
                code: Some(hashed),
                code_sent_at: Some(now),
                tries: 0i64,
            })
            .await?;
        }
        None => {
            create!(Phone {
                user_id: user.id,
                number: number.as_str(),
                code: Some(hashed),
                code_sent_at: Some(now),
            })
            .await?;
        }
    }

    let name = cms_kernel::support::settings::current().await?.site_name.clone();
    let body = format!("{code} is your code for {name}.");
    if texts::send(Text::new(number, body, "sms.check").for_user(user.id)).await? != Outcome::Queued {
        invalid!(number => "Texts can’t be sent at the moment. Try again later.");
    }

    inertia::flash("toast", "Code sent.")?;
    Ok(Redirect::to("/admin/sms/phone"))
}

/// Removes the number; no more texts reach it.
pub async fn destroy(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    if let Some(phone) = of(&user).await? {
        phone.delete().await?;
    }
    inertia::flash("toast", "Phone number removed.")?;
    Ok(Redirect::to("/admin/sms/phone"))
}

pub(crate) async fn of(user: &User) -> laravel::Result<Option<Phone>> {
    Phone::query().filter(Phone::user_id.eq(user.id)).first().await
}

/// The code tied to its number, keyed with the app key, so the stored value is no use without it.
pub(crate) fn hash(code: &str, number: &str) -> String {
    let config = laravel::config();
    let key = config
        .section::<laravel::config::app::App>()
        .key
        .clone()
        .unwrap_or_default();
    let mut mac = Hmac::<Sha256>::new_from_slice(key.as_bytes()).expect("HMAC accepts keys of any length");
    mac.update(format!("sms-code|{number}|{code}").as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

fn random() -> [u8; 4] {
    let mut bytes = [0; 4];
    getrandom::fill(&mut bytes).expect("the system's random source");
    bytes
}
