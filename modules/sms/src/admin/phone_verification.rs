//! Checking a number: the code texted to it, within its time and tries.

use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use laravel::validation::invalid;

use cms_kernel::models::User;

use super::phone::{CODE_MINUTES, TRIES, hash, of};

#[laravel::input]
#[validate(authenticated)]
pub struct CodeInput {
    #[validate(required, max_length(10))]
    code: String,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<CodeInput>,
) -> laravel::Result<Redirect> {
    let Some(mut phone) = of(&user).await? else {
        invalid!(code => "Add your number first.");
    };
    let now = laravel::now().timestamp();
    let fresh = phone
        .code_sent_at
        .and_then(|sent| sent.checked_add(CODE_MINUTES.minutes()).ok())
        .is_some_and(|until| until > now);
    let Some(expected) = phone.code.clone().filter(|_| fresh && phone.tries < TRIES) else {
        invalid!(code => "This code has run out. Save your number again for a new one.");
    };
    let given = input.code.chars().filter(char::is_ascii_digit).collect::<String>();
    if !constant_time_eq(hash(&given, &phone.number).as_bytes(), expected.as_bytes()) {
        let tries = phone.tries + 1;
        update!(phone { tries: tries }).await?;
        invalid!(code => "That isn’t the code we sent.");
    }
    update!(phone {
        verified_at: Some(now),
        code: None::<String>,
        code_sent_at: None::<Timestamp>,
        tries: 0i64,
    })
    .await?;

    inertia::flash("toast", "Phone number checked.")?;
    Ok(Redirect::to("/admin/sms/phone"))
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0, |diff, (x, y)| diff | (x ^ y)) == 0
}
