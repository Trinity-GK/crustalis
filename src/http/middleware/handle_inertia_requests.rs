use std::sync::Arc;

use laravel::inertia::{self, Props, RootPage};
use laravel::prelude::*;
use laravel::view::Html;
use serde::Serialize;
use serde_json::Map;
use ts_rs::TS;

use inertia_core::ssr::HttpGateway;

use crate::config::cms::{AppRole, Cms};
use crate::http::handlers::impersonations::IMPERSONATOR;
use crate::models::{Permission, SiteChoice, User};
use crate::support::consent::{self, SiteConsent};
use crate::support::error_reporting::{self, BrowserReporting};
use crate::support::i18n::{self, Bundle};
use crate::support::menus::{self, SiteMenus};
use crate::support::realtime::{self, RealtimeClient};
use crate::support::{settings, sites};

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user: Option<User> = request.user().await?;
        let config = laravel::config();
        let cms = config.section::<Cms>();
        let site = settings::current().await?;

        let mut permissions = Vec::new();
        if let Some(user) = &user {
            for permission in Permission::all() {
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
        // Only the public site draws the menus.
        let menus = match bundle {
            Bundle::Site => Some(menus::for_site(&locale).await?),
            Bundle::Admin => None,
        };
        let consent = match bundle {
            Bundle::Site => consent::config().await?.map(SiteConsent::from),
            Bundle::Admin => None,
        };

        // People who work on several sites get the switcher (docs/multi-site.md).
        let sites = match (bundle, &user) {
            (Bundle::Admin, Some(user)) => site_switcher(user).await?,
            _ => None,
        };

        let shared = SharedProps {
            locales: crate::support::i18n::locales().supported(),
            locale,
            messages,
            app_name: site.site_name.clone(),
            site: SharedSite {
                tagline: site.tagline.clone(),
                footer_text: site.footer_text.clone(),
                contact_email: site.contact_email.clone(),
            },
            status: request
                .session()
                .ok()
                .and_then(|session| session.get::<String>("status")),
            can_register: cms.role().serves_site() && cms.registration_enabled,
            impersonated_by: impersonator,
            realtime: realtime::client(),
            error_reporting: error_reporting::browser(&config),
            modules: crate::modules::props(bundle),
            menus,
            consent,
            sites,
            links: SharedLinks {
                site: cms.site_url.clone().unwrap_or_default(),
                // Visitors aren't told where the admin panel lives...
                admin: match has(Permission::AdminAccess) {
                    true => cms.admin_url.clone().unwrap_or_default(),
                    false => String::new(),
                },
            },
            auth: SharedAuth {
                can: Can {
                    access_admin: has(Permission::AdminAccess),
                    manage_pages: has(Permission::PagesView),
                    manage_posts: has(Permission::PostsView),
                    manage_media: has(Permission::MediaManage),
                    manage_users: has(Permission::UsersManage),
                    manage_roles: has(Permission::RolesManage),
                    manage_menus: has(Permission::MenusManage),
                    manage_settings: has(Permission::SettingsManage),
                    view_audit: has(Permission::AuditView),
                    manage_system: has(Permission::SystemManage),
                    manage_sites: user.as_ref().is_some_and(User::is_admin),
                },
                content_types: crate::support::content_types::from_modules()
                    .into_iter()
                    .filter(|kind| has(kind.permission(crate::support::content_types::Action::View)))
                    .collect(),
                user,
                permissions,
            },
        };

        let serde_json::Value::Object(props) = serde_json::to_value(shared)? else {
            unreachable!("shared props serialize to an object");
        };

        Ok(props.into_iter().collect())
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

    /// Only the public site is rendered on the server: it's what search engines and first-time
    /// visitors see. The admin panel stays client-rendered, and its pages never reach the site's SSR
    /// bundle (which doesn't contain them).
    fn configure(&self, config: inertia::Config) -> inertia::Config {
        let settings = laravel::config();
        // Browsers only offer the Web Crypto API on secure origins: encrypting history on plain
        // http (a LAN address in development) throws on every visit.
        let config = config.encrypt_history(secure_origin(&settings.app.url.to_string()));

        if !settings.section::<laravel::config::inertia::Inertia>().ssr {
            return config;
        }

        let role = AppRole::current();
        let cms = settings.section::<Cms>();

        let gateway = HttpGateway::new()
            .hot_file(settings.app.public_path("hot"))
            .watch(settings.app.debug)
            .enabled(role.serves_site())
            .except(["admin", "admin/*"]);

        let gateway = match &cms.ssr_url {
            Some(url) => gateway.url(url),
            None => gateway.bundle(settings.app.base_path.join("bootstrap/ssr/ssr.js")),
        };

        config.ssr(gateway)
    }
}

/// Props every page receives. The frontend's types come from this struct (`npm run types:generate`).
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SharedProps {
    locale: String,
    locales: Vec<String>,
    /// Interface strings for this page's bundle, keyed by their English text.
    #[ts(type = "Record<string, string>")]
    messages: Arc<Map<String, serde_json::Value>>,
    app_name: String,
    site: SharedSite,
    /// A one-off notice from the previous request, like "Profile updated."
    status: Option<String>,
    can_register: bool,
    /// The name of the admin viewing the site as this user, if any.
    impersonated_by: Option<String>,
    /// Where to open the WebSocket for live updates; `null` when broadcasting is off.
    realtime: Option<RealtimeClient>,
    /// Where the browser reports errors (Sentry's protocol); `null` when that's off.
    error_reporting: Option<BrowserReporting>,
    /// Props from installed modules, each under its name (src/modules/mod.rs).
    #[ts(type = "Record<string, unknown>")]
    modules: Map<String, serde_json::Value>,
    /// The site's main and footer menus, in the visitor's language (site pages only).
    menus: Option<SiteMenus>,
    /// Third-party scripts waiting for the visitor's consent; `null` when there are none (site only).
    consent: Option<SiteConsent>,
    /// The sites the admin may switch between; `null` with only one (admin pages only).
    sites: Option<SiteSwitcher>,
    links: SharedLinks,
    auth: SharedAuth,
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct SiteSwitcher {
    current: u64,
    choices: Vec<SiteChoice>,
}

async fn site_switcher(user: &User) -> laravel::Result<Option<SiteSwitcher>> {
    let choices = sites::staff_sites(user).await?;
    if choices.len() < 2 {
        return Ok(None);
    }

    Ok(Some(SiteSwitcher {
        current: sites::current_id(),
        choices: choices
            .into_iter()
            .map(|site| SiteChoice {
                id: site.id,
                name: site.name,
            })
            .collect(),
    }))
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SharedSite {
    tagline: String,
    footer_text: String,
    contact_email: String,
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct SharedLinks {
    site: String,
    /// Empty unless the user is staff.
    admin: String,
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct SharedAuth {
    user: Option<User>,
    permissions: Vec<&'static str>,
    can: Can,
    /// The modules' content types this user may view, for the admin sidebar.
    content_types: Vec<&'static crate::support::content_types::ContentType>,
}

/// What the signed-in user may do, for showing and hiding parts of the interface. The server
/// checks every action again.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Can {
    access_admin: bool,
    manage_pages: bool,
    manage_posts: bool,
    manage_media: bool,
    manage_users: bool,
    manage_roles: bool,
    manage_menus: bool,
    manage_settings: bool,
    view_audit: bool,
    manage_system: bool,
    /// Admins only: they work across every site.
    manage_sites: bool,
}

fn secure_origin(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("http://") else {
        return true;
    };
    if rest.starts_with("[::1]") {
        return true;
    }
    let host = rest.split(['/', ':']).next().unwrap_or_default();
    host == "localhost" || host == "127.0.0.1" || host.ends_with(".localhost")
}

#[cfg(test)]
mod tests {
    use super::secure_origin;

    #[test]
    fn history_is_encrypted_only_where_browsers_allow_it() {
        assert!(secure_origin("https://www.example.com"));
        assert!(secure_origin("http://localhost:8001"));
        assert!(secure_origin("http://127.0.0.1:8000"));
        assert!(!secure_origin("http://192.168.0.34:8000"));
    }
}
