use laravel::cookie::EncryptCookies;
use laravel::foundation::ApplicationBuilder;
use laravel::http::Redirect;
use laravel::http::middleware::TokenMismatch;
use laravel::validation::PasswordRule;
use laravel::{Application, inertia, model};

use crate::config::cms::Cms;
use crate::http::middleware::{HandleInertiaRequests, ensure_account_is_active, security_headers};
use crate::models::User;
use crate::routes;
use crate::support::deployment_checks;
use crate::support::i18n::{set_locale, translate_messages};
use crate::support::request_info::capture_request_info;

laravel::db::migrations!(fn migrations = "../../database/migrations");

/// The crates whose `#[derive(Section)]` config, services, events, commands, schedules, auth pages
/// and seeders the framework should pick up. It finds the `app` crate's by itself; the kernel and
/// each module are crates of their own (`cms-module-<name>`, as build.rs requires).
fn discovered_crates() -> Vec<String> {
    let mut crates = vec![env!("CARGO_CRATE_NAME").to_owned()];
    crates.extend(
        crate::modules::installed()
            .iter()
            .map(|module| format!("cms_module_{}", module.name())),
    );
    crates
}

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("../../database/schema"))
        .with_config(|config, env| {
            for name in discovered_crates() {
                config.discover(&name, env);
            }
            crate::support::mail_providers::configure(&mut config.mail);
            for module in crate::modules::installed() {
                module.configure(config);
            }
        })
        .with_services(|app| {
            for name in discovered_crates() {
                app.discover(&name);
            }
            app.mail()
                .extend(crate::support::mail_providers::MAILER, async |_app, _mailer| {
                    Ok(crate::support::mail_providers::CmsTransport)
                });
            app.instance(crate::support::mail_providers::Saved::default());
            crate::support::sessions::register(app);
            app.instance(PasswordRule::min(12).max(128).letters().mixed_case().numbers());
        })
        .with_ticks(crate::support::server_schedule::register)
        .with_seeders(|seeders, _| {
            for name in discovered_crates() {
                seeders.discover(&name);
            }
        })
        .with_auth(|auth, _| {
            for name in discovered_crates() {
                auth.discover(&name);
            }
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, config| {
            let cms = config.section::<Cms>();
            let role = cms.role();
            let modules = crate::modules::enabled(config);
            let channel_modules = modules.clone();
            let api_modules = modules.clone();

            routing
                .web(move |route| routes::web::routes(route, role, &modules))
                .api(move |route| routes::api::routes(route, role, &api_modules))
                .channels(move |channel| routes::channels::routes(channel, &channel_modules))
                .health("/up");
        })
        .with_views(|views, config| {
            // Built assets can come from a CDN (`ASSET_URL`); the root views rewrite their tags...
            views.share("asset_url", config.section::<Cms>().asset_base());
            // Pages that modules add live in modules/<name>/; the root views look their files up here.
            views.share("module_pages", crate::modules::pages());
            // Tags modules add to every page's <head> (`Module::head`), fixed when the app starts.
            views.share("module_head", crate::modules::head(config));
            // Emails' header names and links to the site they're sent for, not to `APP_URL`, which is
            // the admin on its own service. Emails are rendered where they're sent, on that site.
            let app_name = config.app.name.to_string();
            views.minijinja(move |environment| {
                environment.add_function("site_address", crate::support::seo::site_base);
                let app_name = app_name.clone();
                environment.add_function("site_title", move || {
                    crate::support::sites::known_name().unwrap_or_else(|| app_name.clone())
                });
            });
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

            let plain: Vec<&'static str> = crate::modules::installed()
                .iter()
                .flat_map(|module| module.plain_cookies().iter().copied())
                .collect();
            if !plain.is_empty() {
                middleware.replace(EncryptCookies::except(plain));
            }

            // Only in a showcase: one more layer on every request costs stack, and a real site
            // has nothing to refuse.
            let showcase = config.section::<Cms>().showcase_mode;
            middleware.web(|web| {
                if showcase {
                    web.append(crate::support::showcase::refuse_changes);
                }
                web.append(crate::support::sites::resolve_site);
                for module in crate::modules::installed() {
                    web.append(module.web_middleware());
                }
                web.append(ensure_account_is_active)
                    .append(set_locale)
                    .append(translate_messages);
                for module in crate::modules::installed() {
                    web.append(module.page_middleware());
                }
                web.append(inertia::middleware(HandleInertiaRequests));
            });
            middleware.api(|api| {
                if showcase {
                    api.append(crate::support::showcase::refuse_changes);
                }
                api.append(crate::support::sites::resolve_api_site);
            });
        })
        .with_errors(|errors, config| {
            crate::support::error_reporting::register(errors, config);
            // An Inertia form left open past its session goes back to the page with a fresh token,
            // instead of a bare 403.
            errors.render(|_: &TokenMismatch, request, _| {
                request.header("X-Inertia").is_some().then(|| {
                    Redirect::back()
                        .status(303)
                        .with("status", "The page expired. Please try again.")
                })
            });
            errors.report_all(|error| {
                for module in crate::modules::installed() {
                    module.report(error);
                }
            });
        })
        .booted(async |_| {
            for module in crate::modules::enabled(&laravel::config()) {
                module.booted().await;
            }
            if deployment_checks::stays_running(std::env::args()) {
                deployment_checks::log(&laravel::config()).await;
            }
        })
}

pub fn create() -> Application {
    configure().create()
}
