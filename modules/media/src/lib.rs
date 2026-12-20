//! The media library: uploads and folders under Admin → Media, image sizes, framing and
//! placeholders, the `/img` addresses that serve resized copies, and what other modules add to it
//! (`hooks::MediaHooks`): the places that use files, and image services. The pages module requires
//! it, for cover images and the editors' uploads.

pub mod admin;
mod console;
pub mod hooks;
pub mod image_variants;
pub mod models;
pub mod support;
mod tools;

use laravel::auth::Authenticate;
use laravel::config::Config;
use laravel::http::middleware::{PreventRequestForgery, Throttle};
use laravel::prelude::*;
use serde_json::json;

use crate::models::Media as MediaFile;
use crate::support::image_providers::{self, ImageConfig};
use cms_kernel::config::cms::AppRole;
use cms_kernel::http::middleware::{require_permission, require_staff_two_factor, require_verified_email};
use cms_kernel::models::{Permission, User};
use cms_kernel::modules::{
    AccountHooks, Check, Csp, DashboardHooks, Extensions, LinkFuture, Module, SectionFuture, Tile, TilesFuture,
};
use cms_kernel::support::i18n::Bundle;

pub static MODULE: Media = Media;

pub struct Media;

/// Upload files and edit the library: Admin → Media, its folders and the AI tools. The page
/// editors' picker only needs a pages permission.
pub const MANAGE: Permission = Permission::Module("media.manage");

impl Module for Media {
    fn name(&self) -> &'static str {
        "media"
    }

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn AccountHooks>(self);
        extensions.add::<dyn DashboardHooks>(self);
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        // Both services: page bodies (and their previews in the admin) use these addresses.
        route
            .get("/img/{key}/{variant}", image_variants::show)
            .middleware(Throttle::per_minute(300).bucket("images"))
            .without_middleware::<PreventRequestForgery>();

        if role.serves_admin() {
            admin_routes(route);
        }
    }

    fn permissions(&self) -> &'static [(Permission, &'static str)] {
        &[(MANAGE, "Upload and manage media")]
    }

    fn tools(&self) -> &'static [cms_kernel::tools::Tool] {
        tools::TOOLS
    }

    /// The image service's origin, when `IMAGE_PROVIDER` names one that serves from elsewhere.
    fn csp(&self, _bundle: Bundle) -> Csp {
        Csp {
            img: laravel::config()
                .section::<ImageConfig>()
                .origin()
                .into_iter()
                .collect(),
            ..Csp::default()
        }
    }

    fn checks(&self, config: &Config) -> Vec<Check> {
        image_providers::warnings(config.section::<ImageConfig>())
            .into_iter()
            .map(Check::warning)
            .collect()
    }
}

impl AccountHooks for Media {
    /// The files they uploaded, for their data export.
    fn personal_data<'a>(&'a self, user: &'a User) -> SectionFuture<'a> {
        Box::pin(async move {
            let uploaded: Vec<serde_json::Value> = MediaFile::query()
                .filter(MediaFile::uploaded_by.eq(user.id))
                .get()
                .await?
                .into_iter()
                .map(|media| json!({ "name": media.original_name, "url": media.urls().original, "uploaded_at": media.created_at }))
                .collect();
            Ok(Some(json!({ "uploaded": uploaded })))
        })
    }
}

impl DashboardHooks for Media {
    fn overview_tiles<'a>(&'a self, user: &'a User) -> TilesFuture<'a> {
        Box::pin(async move {
            Ok(vec![Tile {
                label: "Images",
                value: MediaFile::in_library().count().await?,
                icon: "i-lucide-image",
                to: user.can_do(MANAGE).await?.then(|| "/admin/media".to_owned()),
            }])
        })
    }

    fn activity_link<'a>(&'a self, subject_type: &'a str, _id: u64, user: &'a User) -> LinkFuture<'a> {
        Box::pin(async move {
            Ok(match subject_type {
                "media" | "media_folder" if user.can_do(MANAGE).await? => Some("/admin/media".to_owned()),
                _ => None,
            })
        })
    }
}

/// Behind the same guards as the core's admin pages, plus the module's permission.
fn admin_routes(route: &mut Router) {
    route
        .prefix("/admin")
        .middleware((
            Authenticate,
            require_permission(Permission::AdminAccess),
            require_permission(MANAGE),
            require_verified_email,
            require_staff_two_factor,
        ))
        .group(|route| {
            route.get("/media", admin::media::index);
            route
                .post("/media", admin::media::store)
                .middleware(Throttle::per_minute(30).bucket("media-uploads"));
            route.put("/media/{media}", admin::media::update);
            route.post("/media/sizes", admin::media_sizes::store);
            route.put("/media/{media}/framing", admin::media_framing::update);
            route.post("/media/moves", admin::media_moves::store);
            route.post("/media-folders", admin::media_folders::store);
            route.put("/media-folders/{media_folder}", admin::media_folders::update);
            route.delete("/media-folders/{media_folder}", admin::media_folders::destroy);
            route.delete("/media/{media}", admin::media::destroy);
        });
}
