use laravel::auth::Auth;
use laravel::inertia::{self, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};

use crate::emit;
use crate::events::{Login, RecoveryCodeUsed, TwoFactorChallengeFailed};
use crate::http::handlers::{dashboard, sessions};
use crate::models::User;
use crate::support::{fingerprint, two_factor};

const PENDING_LOGIN: &str = "two_factor_login";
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

    rate_limit::check(&key, limit).await??;

    let user = match User::find(pending.user_id).await? {
        Some(user)
            if user.has_two_factor()
                && !user.is_suspended()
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
        rate_limit::hit(&key, limit).await?;
        emit!(TwoFactorChallengeFailed { user_id: user.id });

        match recovery_code {
            Some(_) => invalid!(recovery_code => "That recovery code is invalid or has already been used."),
            None => invalid!(code => "That code is invalid or has already been used."),
        }
    }

    rate_limit::clear(&key).await?;
    session.forget(PENDING_LOGIN);

    auth.login(&user).remember(pending.remember).await?;

    emit!(Login {
        user_id: user.id,
        remember: pending.remember,
        via_two_factor: true,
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

async fn spend_recovery_code(user: &User, input: &str) -> laravel::Result<bool> {
    let Some(codes) = &user.two_factor_recovery_codes else {
        return Ok(false);
    };

    let Some(remaining) = two_factor::spend_recovery_code(codes, input) else {
        return Ok(false);
    };

    let left = remaining.len();
    let mut user = user.clone();
    update!(user {
        two_factor_recovery_codes: remaining
    })
    .await?;

    emit!(RecoveryCodeUsed {
        user_id: user.id,
        remaining: left,
    });

    Ok(true)
}

fn now_seconds() -> i64 {
    laravel::now().timestamp().as_second()
}
