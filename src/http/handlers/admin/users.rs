use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;

use crate::http::precognition::Form;
use crate::models::{Role, User, UserPolicy};

#[laravel::input(fills = User)]
#[validate(authorize(UserPolicy::create))]
pub struct NewUser {
    #[validate(required, max_length(255))]
    name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email))]
    email: String,
    role: Role,
    #[validate(required, password, confirmed)]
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
    role: Role,
    #[fill(skip)]
    #[serde(default)]
    suspended: bool,
    #[fill(skip)]
    #[validate(password, confirmed)]
    password: Option<Password>,
}

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(UserPolicy::view_any, ()).await?;

    let users = User::query()
        .order_by(User::name)
        .order_by(User::id)
        .paginate(25)
        .await?;

    Ok(inertia::render("admin/users/Index", props! { users }))
}

pub async fn create(user: Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(UserPolicy::create, ()).await?;

    Ok(inertia::render("admin/users/Form", props! { "user" => None::<User> }))
}

pub async fn store(Form(input): Form<NewUser>) -> laravel::Result<Redirect> {
    create!(User { ..input }).await?;

    inertia::flash("toast", "User created.")?;

    Ok(redirect!(index))
}

pub async fn edit(Authenticated(admin): Authenticated<User>, user: User) -> laravel::Result<Page> {
    admin.authorize(UserPolicy::update, &user).await?;

    let is_self = admin.id == user.id;

    Ok(inertia::render(
        "admin/users/Form",
        props! { user, "isSelf" => is_self },
    ))
}

pub async fn update(
    Authenticated(admin): Authenticated<User>,
    mut user: User,
    Form(input): Form<EditUser>,
) -> laravel::Result<Redirect> {
    if admin.id == user.id && input.role != Role::Admin {
        invalid!(role => "You can't remove your own admin role.");
    }

    if admin.id == user.id && input.suspended {
        invalid!(suspended => "You can't suspend your own account.");
    }

    let suspended_at: Option<Timestamp> = match input.suspended {
        true => Some(user.suspended_at.unwrap_or_else(|| laravel::now().timestamp())),
        false => None,
    };

    update!(user { suspended_at, ..&input }).await?;

    if let Some(password) = &input.password {
        update!(user { password }).await?;
    }

    inertia::flash("toast", "User saved.")?;

    Ok(redirect!(edit, &user))
}

pub async fn destroy(Authenticated(admin): Authenticated<User>, user: User) -> laravel::Result<Redirect> {
    admin.authorize(UserPolicy::delete, &user).await?;

    user.delete().await?;

    inertia::flash("toast", "User deleted.")?;

    Ok(redirect!(index))
}
