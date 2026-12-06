use laravel::inertia::{self, Props, RootPage, props};
use laravel::prelude::*;
use laravel::view::Html;
use serde_json::json;

use crate::config::cms::{AppRole, Cms};
use crate::models::{PagePolicy, User, UserPolicy};

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user: Option<User> = request.user().await?;
        let config = laravel::config();
        let cms = config.section::<Cms>();

        Ok(props! {
            appName => laravel::config().app.name.clone(),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
            canRegister => cms.role().serves_site() && cms.registration_enabled,
            links => json!({
                "site": cms.site_url.clone().unwrap_or_default(),
                "admin": cms.admin_url.clone().unwrap_or_default(),
            }),
            auth => json!({
                "user": user,
                "can": {
                    "managePages": request.can(PagePolicy::view_any, ()).await?,
                    "manageUsers": request.can(UserPolicy::view_any, ()).await?,
                },
            }),
        })
    }

    /// Each service ships its own frontend: the public site (shadcn-vue + Tailwind) or the admin
    /// panel (Nuxt UI). They never share a bundle, a stylesheet or a content security policy.
    fn root_view(&self, page: &RootPage<'_>) -> laravel::Result<Html> {
        let view = match AppRole::current().is_admin_path(&page.page().url) {
            true => "admin",
            false => "site",
        };

        page.view(view).render()
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }

    fn configure(&self, config: inertia::Config) -> inertia::Config {
        config.encrypt_history(true)
    }
}
