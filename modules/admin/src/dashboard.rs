use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use std::collections::BTreeMap;

use cms_kernel::events::ContentChanged;
use cms_kernel::models::{AuditLog, Permission, User};
use cms_kernel::modules::Tile;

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
        true => Some(cms_kernel::support::updates::status().await?).filter(|status| status.available),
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
            // Cards installed modules add (`DashboardHooks::dashboard`), by module name.
            cards => inertia::lazy(async move || cms_kernel::modules::dashboard_cards(&card_viewer).await)
                .live(inertia::on(&ContentChanged {})?),
        },
    ))
}

/// Where each activity row leads, by log id: what a module says (`DashboardHooks::activity_link`, such as
/// the user, role or page it's about), when that still exists and the viewer may open it.
async fn activity_links(activity: &[AuditLog], user: &User) -> laravel::Result<BTreeMap<u64, String>> {
    let mut links = BTreeMap::new();

    for entry in activity {
        let (Some(kind), Some(id)) = (entry.subject_type.as_deref(), entry.subject_id) else {
            continue;
        };
        if let Some(link) = cms_kernel::modules::activity_link(kind, id as u64, user).await? {
            links.insert(entry.id, link);
        }
    }

    Ok(links)
}

/// The modules' tiles (`DashboardHooks::overview_tiles`), in install order: people first, with accounts.
async fn tiles(user: &User) -> laravel::Result<Vec<Tile>> {
    cms_kernel::modules::overview_tiles(user).await
}
