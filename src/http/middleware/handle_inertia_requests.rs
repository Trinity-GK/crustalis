use laravel::inertia::{self, Props, RootPage, props};
use laravel::prelude::*;
use laravel::view::Html;
use serde_json::json;

use crate::config::cms::{AppRole, Cms};
use crate::http::handlers::impersonations::IMPERSONATOR;
use crate::models::{Permission, User};
use crate::support::i18n::{self, Bundle, LocaleConfig};
use crate::support::settings;

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user: Option<User> = request.user().await?;
        let config = laravel::config();
        let cms = config.section::<Cms>();
        let site = settings::current().await?;

        let mut permissions = Vec::new();
        if let Some(user) = &user {
            for permission in Permission::ALL {
                if user.can_do(permission).await? {
                    permissions.push(permission.key());
                }
            }
        }

        let has = |permission: Permission| permissions.contains(&permission.key());

        let impersonator: Option<String> = request
            .session()
            .ok()
            .and_then(|session| session.get::<String>(&format!("{IMPERSONATOR}.name")));

        let locale = i18n::current();
        let bundle = match AppRole::current().is_admin_path(request.path()) {
            true => Bundle::Admin,
            false => Bundle::Site,
        };
        let messages = i18n::messages(&locale, bundle);

        Ok(props! {
            locale => locale.clone(),
            locales => config.section::<LocaleConfig>().supported(),
            messages => messages.as_ref(),
            appName => site.site_name.clone(),
            site => json!({ "tagline": site.tagline, "footerText": site.footer_text, "contactEmail": site.contact_email }),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
            canRegister => cms.role().serves_site() && cms.registration_enabled,
            impersonatedBy => impersonator,
            links => json!({
                "site": cms.site_url.clone().unwrap_or_default(),
                // Visitors aren't told where the admin panel lives...
                "admin": if has(Permission::AdminAccess) { cms.admin_url.clone().unwrap_or_default() } else { String::new() },
            }),
            auth => json!({
                "user": user,
                "permissions": permissions,
                "can": {
                    "accessAdmin": has(Permission::AdminAccess),
                    "managePages": has(Permission::PagesView),
                    "manageMedia": has(Permission::MediaManage),
                    "manageUsers": has(Permission::UsersManage),
                    "manageRoles": has(Permission::RolesManage),
                    "manageSettings": has(Permission::SettingsManage),
                    "viewAudit": has(Permission::AuditView),
                    "manageSystem": has(Permission::SystemManage),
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
