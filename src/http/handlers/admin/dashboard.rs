use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use std::collections::BTreeMap;

use crate::events::ContentChanged;
use crate::models::{AuditLog, Media, Permission, User};
use crate::modules::Tile;

pub async fn show(user: Authenticated<User>) -> laravel::Result<Page> {
    let activity: Vec<AuditLog> = match user.can_do(Permission::AuditView).await? {
        true => {
            AuditLog::on_site()
                .order_by(AuditLog::id.desc())
                .limit(10)
                .get()
                .await?
        }
        false => {
            AuditLog::on_site()
                .filter(AuditLog::actor_id.eq(user.id))
                .order_by(AuditLog::id.desc())
                .limit(10)
                .get()
                .await?
        }
    }
    .into_iter()
    .map(AuditLog::translated)
    .collect();

    let links = activity_links(&activity, &user).await?;
    // Only those who look after the installation hear about releases; nobody else can act on one.
    let update = match user.can_do_everywhere(Permission::SystemManage).await? {
        true => Some(crate::support::updates::status().await?).filter(|status| status.available),
        false => None,
    };
    let viewer: User = (*user).clone();
    let card_viewer = viewer.clone();

    // The tiles and the modules' cards (the pages module's approval queue among them) update while
    // the overview is open (see `ContentChanged`).
    Ok(inertia::render(
        "admin/Dashboard",
        props! {
            tiles => inertia::lazy(async move || tiles(&viewer).await).live(inertia::on(&ContentChanged {})?),
            activity,
            "activityLinks" => links,
            update,
            // Cards installed modules add (`Module::dashboard`), by module name.
            cards => inertia::lazy(async move || crate::modules::dashboard_cards(&card_viewer).await)
                .live(inertia::on(&ContentChanged {})?),
        },
    ))
}

/// Where each activity row leads, by log id: the user or role it's about, or what a module says
/// (`Module::activity_link`, such as a page), when that still exists and the viewer may open it.
async fn activity_links(activity: &[AuditLog], user: &User) -> laravel::Result<BTreeMap<u64, String>> {
    let manages_users = user.can_do(Permission::UsersManage).await?;
    let manages_roles = user.can_do(Permission::RolesManage).await?;
    let mut links = BTreeMap::new();

    for entry in activity {
        let (Some(kind), Some(id)) = (entry.subject_type.as_deref(), entry.subject_id) else {
            continue;
        };
        let link = match kind {
            "user" if manages_users => Some(format!("/admin/users/{id}/edit")),
            "role" if manages_roles => Some(format!("/admin/roles/{id}/edit")),
            "media" | "media_folder" => Some("/admin/media".to_owned()),
            kind => crate::modules::activity_link(kind, id as u64, user).await?,
        };
        if let Some(link) = link {
            links.insert(entry.id, link);
        }
    }

    Ok(links)
}

/// The kernel's tiles around the modules' (`Module::overview_tiles`): people first, images last.
async fn tiles(user: &User) -> laravel::Result<Vec<Tile>> {
    let mut tiles = vec![Tile {
        label: "Users",
        value: User::query().count().await?,
        icon: "i-lucide-users",
        to: user
            .can_do(Permission::UsersManage)
            .await?
            .then(|| "/admin/users".to_owned()),
    }];
    tiles.extend(crate::modules::overview_tiles(user).await?);
    tiles.push(Tile {
        label: "Images",
        value: Media::in_library().count().await?,
        icon: "i-lucide-image",
        to: user
            .can_do(Permission::MediaManage)
            .await?
            .then(|| "/admin/media".to_owned()),
    });
    Ok(tiles)
}
