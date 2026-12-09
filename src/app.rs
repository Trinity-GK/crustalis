use laravel::foundation::ApplicationBuilder;
use laravel::validation::PasswordRule;
use laravel::{Application, inertia, model};

use crate::config::cms::Cms;
use crate::http::middleware::{
    HandleInertiaRequests, ensure_account_is_active, imported_redirects, security_headers, share_fonts,
};
use crate::models::User;
use crate::routes;
use crate::support::deployment_checks;
use crate::support::i18n::{set_locale, translate_messages};
use crate::support::request_info::capture_request_info;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_migrations(crate::modules::migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_services(|app| {
            app.instance(PasswordRule::min(12).max(128).letters().mixed_case().numbers());
        })
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, config| {
            let cms = config.section::<Cms>();
            let role = cms.role();
            let modules = crate::modules::enabled(config);
            let channel_modules = modules.clone();

            routing
                .web(move |route| routes::web::routes(route, role, &modules))
                .api(move |route| routes::api::routes(route, role))
                .channels(move |channel| routes::channels::routes(channel, &channel_modules))
                .health("/up");
        })
        .with_views(|views, config| {
            // Built assets can come from a CDN (`ASSET_URL`); the root views rewrite their tags...
            views.share("asset_url", config.section::<Cms>().asset_base());
            // Pages that modules add live in modules/<name>/; the root views look their files up here.
            views.share("module_pages", crate::modules::pages());
        })
        .with_middleware(|middleware, config| {
            let proxies: Vec<String> = config
                .section::<Cms>()
                .trusted_proxies
                .iter()
                .map(|proxy| proxy.trim().to_owned())
                .filter(|proxy| !proxy.is_empty())
                .collect();
            if !proxies.is_empty() {
                middleware.trust_proxies(proxies);
            }

            middleware.append(security_headers).append(capture_request_info);

            middleware.web(|web| {
                web.append(crate::support::sites::resolve_site)
                    .append(crate::support::not_found::redirect_or_log_not_found)
                    .append(ensure_account_is_active)
                    .append(imported_redirects)
                    .append(crate::support::analytics::count_page_views)
                    .append(set_locale)
                    .append(translate_messages)
                    .append(share_fonts)
                    .append(inertia::middleware(HandleInertiaRequests));
            });
            middleware.api(|api| {
                api.append(crate::support::sites::resolve_api_site);
            });
        })
        .with_errors(crate::support::error_reporting::register)
        .booted(async |_| deployment_checks::log(&laravel::config()).await)
}

pub fn create() -> Application {
    configure().create()
}
