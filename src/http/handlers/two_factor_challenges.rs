use laravel::auth::Auth;
use laravel::db;
use laravel::inertia::{self, props};
use laravel::mail;
use laravel::model::update;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};

use crate::emit;
use crate::events::{Login, LoginMethod, RecoveryCodeUsed, TwoFactorChallengeFailed};
use crate::http::handlers::{dashboard, sessions};
use crate::mail::TwoFactorAlertEmail;
use crate::models::User;
use crate::support::{fingerprint, i18n, two_factor};

const PENDING_LOGIN: &str = "two_factor_login";
/// Wrong codes allowed per account per day, on top of the per-minute limit, so slow guessing over
/// weeks doesn't add up.
pub const DAILY_WRONG_CODES: u32 = 30;
pub const DAILY_LIMIT: Limit = Limit::per_day(DAILY_WRONG_CODES);

const CHALLENGE_SECONDS: i64 = 5 * 60;

/// A login that passed the password check and is waiting for its second factor. It carries a
/// fingerprint of the password hash, so changing or resetting the password cancels the challenge
/// (as in laravel/rust-framework#269)...
#[derive(Serialize, Deserialize)]
pub struct PendingLogin {
    user_id: u64,
    remember: bool,
    expires_at: i64,
    password: String,
}

impl PendingLogin {
    pub fn start(session: &Session, user: &User, remember: bool) -> laravel::Result<()> {
        session.put(
            PENDING_LOGIN,
            Self {
                user_id: user.id,
                remember,
                expires_at: now_seconds() + CHALLENGE_SECONDS,
                password: fingerprint::sha256(user.password.as_str()),
            },
        );

        session.regenerate()?;

        Ok(())
    }

    fn current(session: &Session) -> Option<Self> {
        let pending: Self = session.get(PENDING_LOGIN)?;

        if pending.expires_at < now_seconds() {
            session.forget(PENDING_LOGIN);
            return None;
        }

        Some(pending)
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct Challenge {
    #[validate(max_length(16))]
    code: Option<String>,
    #[validate(max_length(32))]
    recovery_code: Option<String>,
}

pub async fn create(session: Session) -> laravel::Result<Response> {
    if PendingLogin::current(&session).is_none() {
        return Ok(redirect!(sessions::create).into_response());
    }

    Ok(inertia::render("auth/TwoFactorChallenge", props! {}).into_response())
}

pub async fn store(auth: Auth<User>, session: Session, Valid(form): Valid<Challenge>) -> laravel::Result<Redirect> {
    let Some(pending) = PendingLogin::current(&session) else {
        return Ok(redirect!(sessions::create).with("status", "Your login expired. Please log in again."));
    };

    let limit = Limit::per_minute(5);
    let key = format!("two-factor:{}", pending.user_id);
    let daily_key = format!("two-factor-day:{}", pending.user_id);

    // Counted before the code is checked, so guesses sent all at once can't slip in under the
    // limit; a right code clears the count.
    rate_limit::attempt(&key, limit).await??;
    rate_limit::attempt(&daily_key, DAILY_LIMIT).await??;

    let user = match User::find(pending.user_id).await? {
        Some(user)
            if user.has_two_factor()
                && user.may_sign_in()
                && fingerprint::sha256(user.password.as_str()) == pending.password =>
        {
            user
        }
        _ => {
            session.forget(PENDING_LOGIN);
            return Ok(redirect!(sessions::create));
        }
    };

    let recovery_code = form.recovery_code.as_deref().filter(|code| !code.trim().is_empty());

    let passed = match (form.code.as_deref(), recovery_code) {
        (_, Some(recovery_code)) => spend_recovery_code(&user, recovery_code).await?,
        (Some(code), None) => accept_code(&user, code).await?,
        (None, None) => false,
    };

    if !passed {
        emit!(TwoFactorChallengeFailed { user_id: user.id });

        // Whoever is guessing already has the password. The day's last allowed guess tells the owner...
        if rate_limit::check(&daily_key, DAILY_LIMIT).await?.is_err() {
            let locale = user.locale.clone().unwrap_or_else(i18n::current);
            mail::to(&user).queue(TwoFactorAlertEmail { locale }).await?;
        }

        match recovery_code {
            Some(_) => invalid!(recovery_code => "That recovery code is invalid or has already been used."),
            None => invalid!(code => "That code is invalid or has already been used."),
        }
    }

    rate_limit::clear(&key).await?;
    rate_limit::clear(&daily_key).await?;
    session.forget(PENDING_LOGIN);

    auth.login(&user).remember(pending.remember).await?;

    emit!(Login {
        user_id: user.id,
        remember: pending.remember,
        method: LoginMethod::TwoFactor,
    });

    Ok(Redirect::intended(dashboard::show, ()))
}

/// Accepts a TOTP code at most once: the step is recorded with a conditional update, so two
/// requests racing with the same code can't both win...
pub async fn accept_code(user: &User, code: &str) -> laravel::Result<bool> {
    let Some(secret) = &user.two_factor_secret else {
        return Ok(false);
    };

    let Some(step) = two_factor::verify(secret, code, user.two_factor_last_step)? else {
        return Ok(false);
    };

    let unused = User::two_factor_last_step.is_null() | User::two_factor_last_step.lt(step);

    let claimed = update!(User::query().filter(User::id.eq(user.id) & unused) {
        two_factor_last_step: step,
    })
    .await?;

    Ok(claimed == 1)
}

/// Spends a recovery code at most once: the codes are re-read under a row lock inside a transaction,
/// so two requests racing with different codes can't each write back the other's spent code.
async fn spend_recovery_code(user: &User, input: &str) -> laravel::Result<bool> {
    let left = db::transaction_with_attempts(3, async |_| {
        let Some(mut locked) = User::query()
            .filter(User::id.eq(user.id))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(None);
        };

        let Some(codes) = &locked.two_factor_recovery_codes else {
            return Ok(None);
        };

        let Some(remaining) = two_factor::spend_recovery_code(codes, input) else {
            return Ok(None);
        };

        let left = remaining.len();
        update!(locked {
            two_factor_recovery_codes: remaining
        })
        .await?;

        Ok(Some(left))
    })
    .await?;

    let Some(left) = left else {
        return Ok(false);
    };

    emit!(RecoveryCodeUsed {
        user_id: user.id,
        remaining: left,
    });

    Ok(true)
}

fn now_seconds() -> i64 {
    laravel::now().timestamp().as_second()
}
