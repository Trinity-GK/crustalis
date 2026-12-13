//! The fake data a showcase runs on (`SHOWCASE_MODE=true`, src/support/showcase.rs): the demo
//! accounts and content, more people and an audit trail, then each module's own
//! (`Module::showcase`; the pages module's blog in English and Japanese, with revisions). Dates are relative to now, so "3 days ago"
//! always reads right. It refuses to run anywhere but a showcase's throwaway database.

use laravel::db::seeder;
use laravel::model::{create, update};
use laravel::prelude::*;

use crate::models::User;
use crate::support::audit::Entry;

/// People besides the demo accounts: name and role; the last two are suspended.
const PEOPLE: &[(&str, &str)] = &[
    ("Mina Sato", "editor"),
    ("Jonas Weber", "writer"),
    ("Priya Nair", "writer"),
    ("Tom Okafor", "user"),
    ("Lena Novak", "user"),
    ("Kenji Watanabe", "editor"),
    ("Sofia Rossi", "user"),
    ("Ali Hassan", "user"),
    ("Emma Brown", "user"),
    ("Yuki Tanaka", "user"),
    ("Noah Kim", "user"),
    ("Chloe Martin", "user"),
    ("Mateo Garcia", "user"),
    ("Hana Ito", "user"),
    ("Oscar Lind", "user"),
    ("Spam Bot", "user"),
    ("Old Contractor", "writer"),
];

#[seeder]
pub async fn showcase() -> laravel::Result<()> {
    if !crate::support::showcase::is_on() {
        return Err(laravel::Error::msg(
            "the showcase seeder only runs in showcase mode (SHOWCASE_MODE=true), on its own database",
        ));
    }

    super::database().await?;
    super::demo::fill().await?;
    let admin = User::first_where(User::email.eq("demo-admin@example.test"))
        .await?
        .ok_or_else(|| laravel::Error::msg("the demo accounts are missing"))?;

    for (index, (name, role)) in PEOPLE.iter().enumerate() {
        let email = format!("{}@example.test", name.to_lowercase().replace(' ', "."));
        let mut person = create!(User {
            name: *name,
            email: email.as_str(),
            role: *role,
            password: super::DEMO_PASSWORD,
            email_verified_at: laravel::now().minus((index as i64 * 9 + 3).days()),
        })
        .await?;
        if index + 2 >= PEOPLE.len() {
            update!(person {
                suspended_at: laravel::now().minus(4.days())
            })
            .await?;
        }
    }

    for (event, description) in [
        ("user.created", "Created Mina Sato"),
        ("role.updated", "Changed the Writer role"),
        ("settings.updated", "Changed the site settings"),
        ("media.uploaded", "Uploaded team-photo.jpg"),
    ] {
        Entry::new(event, description).by(admin.id).record().await;
    }

    crate::modules::showcase().await
}
