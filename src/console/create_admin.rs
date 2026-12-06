use std::io::{IsTerminal, Read};

use laravel::console::{Console, command};
use laravel::hash::Password;
use laravel::model::create;

use crate::models::{Role, User};

/// Create an administrator account. Prompts for anything not passed as an option; without a terminal,
/// the password is read from stdin (never from an option, so it stays out of shell history)...
#[command("user:create-admin")]
pub async fn create_admin(
    /// The admin's display name.
    #[arg(long)]
    name: Option<String>,
    /// The admin's email address.
    #[arg(long)]
    email: Option<String>,
    console: &mut Console,
) -> laravel::Result<()> {
    let name = match name {
        Some(name) => name,
        None => console.ask("Name").required(true).await?,
    };

    let email = match email {
        Some(email) => email,
        None => console.ask("Email address").required(true).await?,
    }
    .trim()
    .to_lowercase();

    if !email.contains('@') {
        console.error("That doesn't look like an email address.");
        return Ok(());
    }

    if User::first_where(User::email.eq(&email)).await?.is_some() {
        console.error("A user with that email address already exists.");
        return Ok(());
    }

    let password = if std::io::stdin().is_terminal() {
        console
            .password("Password (12+ characters, mixed case, a number)")
            .required(true)
            .validate(|password: &String| match is_strong(password) {
                true => Ok(()),
                false => Err("Use at least 12 characters with upper and lower case letters and a number."),
            })
            .await?
    } else {
        let mut input = String::new();
        std::io::stdin().read_to_string(&mut input)?;
        input.lines().next().unwrap_or_default().to_owned()
    };

    if !is_strong(&password) {
        console.error("Use at least 12 characters with upper and lower case letters and a number.");
        return Ok(());
    }

    create!(User {
        name: &name,
        email: &email,
        password: Password::from(password),
        role: Role::Admin,
        email_verified_at: laravel::now(),
    })
    .await?;

    console.success(format!("Admin {email} created."));

    Ok(())
}

fn is_strong(password: &str) -> bool {
    password.chars().count() >= 12
        && password.chars().count() <= 128
        && password.chars().any(char::is_lowercase)
        && password.chars().any(char::is_uppercase)
        && password.chars().any(|c| c.is_ascii_digit())
}
