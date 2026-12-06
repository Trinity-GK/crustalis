use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde_json::json;

use crate::config::cms::Cms;
use crate::models::{PagePolicy, User, UserPolicy};

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user: Option<User> = request.user().await?;

        Ok(props! {
            appName => laravel::config().app.name.clone(),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
            canRegister => laravel::config().section::<Cms>().registration_enabled,
            auth => json!({
                "user": user,
                "can": {
                    "managePages": request.can(PagePolicy::view_any, ()).await?,
                    "manageUsers": request.can(UserPolicy::view_any, ()).await?,
                },
            }),
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }

    fn configure(&self, config: inertia::Config) -> inertia::Config {
        config.encrypt_history(true)
    }
}
