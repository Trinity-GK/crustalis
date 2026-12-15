use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde_json::json;

use crate::breached_passwords::NotBreached;
use cms_kernel::http::precognition::Form;
use cms_kernel::models::{Role, User, UserPolicy};
use cms_kernel::support::audit::Entry;
use cms_kernel::support::content_cache;
use cms_kernel::support::queries::escape_like;
use ts_rs::TS;

#[laravel::input(fills = User)]
#[validate(authorize(UserPolicy::create))]
pub struct NewUser {
    #[validate(required, max_length(255))]
    name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email))]
    email: String,
    #[validate(required, exists(Role::key))]
    role: String,
    #[validate(required, password, confirmed, NotBreached)]
    password: Password,
}

#[laravel::input(fills = User)]
#[validate(authorize(UserPolicy::update, route("user")))]
pub struct EditUser {
    #[validate(required, max_length(255))]
    name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email, ignore = route("user")))]
    email: String,
    #[validate(required, exists(Role::key))]
    role: String,
    #[fill(skip)]
    #[serde(default)]
    suspended: bool,
    #[fill(skip)]
    #[validate(password, confirmed, NotBreached)]
    password: Option<Password>,
}

#[laravel::query]
pub struct UserFilters {
    #[default]
    search: String,
    role: Option<String>,
}

pub async fn index(user: Authenticated<User>, Query(filters): Query<UserFilters>) -> laravel::Result<Page> {
    user.authorize(UserPolicy::view_any, ()).await?;

    let mut query = User::query();

    if let Some(role) = filters.role.as_deref().filter(|role| !role.is_empty()) {
        query = query.filter(User::role.eq(role));
    }

    let search = filters.search.trim().to_lowercase();
    if !search.is_empty() {
        let pattern = format!("%{}%", escape_like(&search));
        query = query.filter(User::email.like(pattern.clone()) | User::name.like(pattern));
    }

    let users = query
        .order_by(User::name)
        .order_by(User::id)
        .paginate(25)
        .await?
        .with_query_string();

    Ok(inertia::render(
        "admin/users/Index",
        props! {
            users,
            "roles" => roles().await?,
            "filters" => json!({ "search": search, "role": filters.role }),
        },
    ))
}

pub async fn create(user: Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(UserPolicy::create, ()).await?;

    Ok(inertia::render(
        "admin/users/Form",
        props! { "user" => None::<User>, "roles" => grantable_roles(&user).await? },
    ))
}

pub async fn store(Authenticated(admin): Authenticated<User>, Form(input): Form<NewUser>) -> laravel::Result<Redirect> {
    if !admin.may_grant_role(&input.role).await? {
        invalid!(role => "You can't give someone more permissions than you have.");
    }

    let user = create!(User { ..input }).await?;

    Entry::new("user.created", format!("Created user {}", user.email))
        .by(admin.id)
        .on("user", user.id)
        .with(json!({ "role": user.role }))
        .record()
        .await;

    inertia::flash("toast", "User created.")?;

    // Roles for each site, 2FA and signing in as them are on the edit screen.
    Ok(redirect!(edit, &user))
}

pub async fn edit(Authenticated(admin): Authenticated<User>, user: User) -> laravel::Result<Page> {
    admin.authorize(UserPolicy::update, &user).await?;

    let is_self = admin.id == user.id;
    let can_impersonate = admin.can(UserPolicy::impersonate, &user).await?;

    Ok(inertia::render(
        "admin/users/Form",
        props! {
            user,
            "isSelf" => is_self,
            "canImpersonate" => can_impersonate,
            "roles" => grantable_roles(&admin).await?,
            "siteRoles" => crate::admin::user_site_roles::choices(&admin, &user).await?,
        },
    ))
}

pub async fn update(
    Authenticated(admin): Authenticated<User>,
    mut user: User,
    Form(input): Form<EditUser>,
) -> laravel::Result<Redirect> {
    if admin.id == user.id && input.role != user.role {
        invalid!(role => "You can't change your own role.");
    }

    if admin.id == user.id && input.suspended {
        invalid!(suspended => "You can't suspend your own account.");
    }

    if input.role != user.role && !admin.may_grant_role(&input.role).await? {
        invalid!(role => "You can't give someone more permissions than you have.");
    }

    let before = (user.role.clone(), user.is_suspended());

    let suspended_at: Option<Timestamp> = match input.suspended {
        true => Some(user.suspended_at.unwrap_or_else(|| laravel::now().timestamp())),
        false => None,
    };

    update!(user { suspended_at, ..&input }).await?;

    if let Some(password) = &input.password {
        update!(user { password }).await?;
        cms_kernel::emit!(cms_kernel::events::PasswordChanged { user_id: user.id });
        cms_kernel::emit!(cms_kernel::events::SignedOutElsewhere { user_id: user.id });

        Entry::new("user.password_set", format!("Set a new password for {}", user.email))
            .by(admin.id)
            .on("user", user.id)
            .record()
            .await;
    }

    if before.0 != user.role {
        Entry::new(
            "user.role_changed",
            format!("Changed {}'s role to {}", user.email, user.role),
        )
        .by(admin.id)
        .on("user", user.id)
        .with(json!({ "from": before.0, "to": user.role }))
        .record()
        .await;
    }

    if before.1 != user.is_suspended() {
        let (event, verb) = match user.is_suspended() {
            true => ("user.suspended", "Suspended"),
            false => ("user.unsuspended", "Unsuspended"),
        };

        Entry::new(event, format!("{verb} {}", user.email))
            .by(admin.id)
            .on("user", user.id)
            .record()
            .await;
        // What a member wrote leaves the site's cached pages and sitemap with them, and comes back.
        content_cache::changed().await?;
    }

    Entry::new("user.updated", format!("Updated user {}", user.email))
        .by(admin.id)
        .on("user", user.id)
        .record()
        .await;

    inertia::flash("toast", "User saved.")?;

    Ok(redirect!(edit, &user))
}

pub async fn destroy(Authenticated(admin): Authenticated<User>, user: User) -> laravel::Result<Redirect> {
    admin.authorize(UserPolicy::delete, &user).await?;

    let (id, email) = (user.id, user.email.clone());
    user.erase().await?;

    Entry::new("user.deleted", format!("Deleted user {email}"))
        .by(admin.id)
        .on("user", id)
        .record()
        .await;

    inertia::flash("toast", "User deleted.")?;

    Ok(redirect!(index))
}

#[derive(serde::Serialize, TS)]
#[ts(export)]
struct RoleOption {
    label: String,
    value: String,
}

async fn roles() -> laravel::Result<Vec<RoleOption>> {
    Ok(Role::query()
        .order_by(Role::id)
        .get()
        .await?
        .into_iter()
        .map(|role| RoleOption {
            label: role.name,
            value: role.key,
        })
        .collect())
}

/// Roles the acting user may hand out: never one with permissions they don't hold themselves.
async fn grantable_roles(actor: &User) -> laravel::Result<Vec<RoleOption>> {
    let mut grantable = Vec::new();

    for role in Role::query().order_by(Role::id).get().await? {
        if actor.may_grant_role(&role.key).await? {
            grantable.push(RoleOption {
                label: role.name,
                value: role.key,
            });
        }
    }

    Ok(grantable)
}
