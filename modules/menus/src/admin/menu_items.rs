//! The site's menus (`main` in the header, `footer`): links to pages or URLs, with a label per
//! language. Changes show on the site at once (the menus are part of the content cache).

use std::collections::BTreeMap;

use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;
use ts_rs::TS;

use crate::models::{MENUS, MenuItem, is_safe_url};
use cms_kernel::events::ContentChanged;
use cms_kernel::http::precognition::Form;
use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;
use cms_kernel::support::content_cache;
use cms_module_pages::models::Page as CmsPage;

use crate::content_icons;

#[laravel::query]
pub struct MenuQuery {
    #[default]
    menu: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct MenuItemInput {
    #[validate(one_of("main", "footer"))]
    menu: String,

    #[validate(required, max_length(80))]
    label: String,

    /// Labels in other languages; empty ones fall back to `label`. (Empty strings arrive as null.)
    #[serde(default)]
    labels: BTreeMap<String, Option<String>>,

    page_id: Option<u64>,

    /// The top-level item this one is listed under, as a submenu.
    parent_id: Option<u64>,

    #[validate(max_length(2000))]
    url: Option<String>,

    #[serde(default)]
    new_tab: bool,

    /// One of `content_icons`, or none.
    icon: Option<String>,
}

/// A menu item as the editor shows it.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EditableMenuItem {
    id: u64,
    menu: String,
    parent_id: Option<u64>,
    label: String,
    labels: BTreeMap<String, String>,
    page_id: Option<u64>,
    /// The linked page's title, or `None` for a URL (or a page that was deleted).
    page_title: Option<String>,
    url: Option<String>,
    new_tab: bool,
    icon: Option<String>,
}

pub async fn index(Query(query): Query<MenuQuery>) -> laravel::Result<Page> {
    let menu = match MENUS.contains(&query.menu.as_str()) {
        true => query.menu,
        false => MENUS[0].to_owned(),
    };

    let pages: Vec<serde_json::Value> = CmsPage::on_site()
        .filter(CmsPage::deleted_at.is_null())
        .order_by(CmsPage::title.asc())
        .get()
        .await?
        .into_iter()
        .map(|page| {
            // Pages, posts and other types are picked from one list: each says what it is.
            let kind = cms_module_pages::support::content_types::of(&page).singular;
            serde_json::json!({ "id": page.id, "title": page.title, "status": page.status, "type": kind })
        })
        .collect();

    let titles: BTreeMap<u64, String> = pages
        .iter()
        .filter_map(|page| Some((page["id"].as_u64()?, page["title"].as_str()?.to_owned())))
        .collect();

    let items: Vec<EditableMenuItem> = MenuItem::of(&menu)
        .await?
        .into_iter()
        .map(|item| EditableMenuItem {
            page_title: item.page_id.and_then(|id| titles.get(&id).cloned()),
            labels: item.translated_labels(),
            id: item.id,
            menu: item.menu,
            parent_id: item.parent_id,
            label: item.label,
            page_id: item.page_id,
            url: item.url,
            new_tab: item.new_tab,
            icon: item.icon,
        })
        .collect();

    let locales = cms_kernel::support::i18n::locales();
    let original = locales.content_default();
    let translations: Vec<String> = locales
        .supported()
        .into_iter()
        .filter(|locale| *locale != original)
        .collect();

    Ok(inertia::render(
        "admin/Menus",
        props! { menu, items, pages, "languages" => translations, "icons" => content_icons::all() },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Form(input): Form<MenuItemInput>,
) -> laravel::Result<Redirect> {
    let item = add(&user, &input).await?;
    inertia::flash("toast", "Menu item added.")?;

    Ok(Redirect::to(format!("/admin/menus?menu={}", item.menu)))
}

/// Adds the item `input` describes at the end of its menu (or submenu), as `user`. The admin
/// form and the AI tools both come through here.
pub async fn add(user: &User, input: &MenuItemInput) -> laravel::Result<MenuItem> {
    let target = link(input).await?;
    let parent_id = parent(input, None).await?;
    let icon = icon(input)?;
    let position = MenuItem::of(&input.menu)
        .await?
        .iter()
        .filter(|item| item.parent_id == parent_id)
        .map(|item| item.position + 1)
        .max()
        .unwrap_or(0);

    let item = create!(MenuItem {
        menu: &input.menu,
        parent_id,
        position,
        label: input.label.trim(),
        labels: labels_json(&input.labels),
        page_id: target.0,
        url: target.1,
        new_tab: input.new_tab,
        icon,
    })
    .await?;

    changed(
        user,
        "menu.item_added",
        format!("Added “{}” to the {}", item.label, menu_name(&item.menu)),
    )
    .await;

    Ok(item)
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut item: MenuItem,
    Form(input): Form<MenuItemInput>,
) -> laravel::Result<Redirect> {
    let (page_id, url) = link(&input).await?;
    let parent_id = parent(&input, Some(&item)).await?;
    let icon = icon(&input)?;
    let moved_menu = input.menu != item.menu;
    let position = match input.menu == item.menu && parent_id == item.parent_id {
        true => item.position,
        // Moved to the other menu or another submenu: it goes to the end there.
        false => MenuItem::of(&input.menu)
            .await?
            .iter()
            .filter(|other| other.parent_id == parent_id)
            .map(|other| other.position + 1)
            .max()
            .unwrap_or(0),
    };

    update!(item {
        menu: &input.menu,
        parent_id,
        position,
        label: input.label.trim(),
        labels: labels_json(&input.labels),
        page_id,
        url,
        new_tab: input.new_tab,
        icon,
    })
    .await?;

    // Its submenu moves with it.
    if moved_menu {
        for mut child in MenuItem::on_site()
            .filter(MenuItem::parent_id.eq(item.id))
            .get()
            .await?
        {
            update!(child { menu: &item.menu }).await?;
        }
    }

    changed(
        &user,
        "menu.item_changed",
        format!("Changed “{}” in the {}", item.label, menu_name(&item.menu)),
    )
    .await;
    inertia::flash("toast", "Menu item saved.")?;

    Ok(Redirect::to(format!("/admin/menus?menu={}", item.menu)))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, item: MenuItem) -> laravel::Result<Redirect> {
    let menu = remove(&user, item).await?;
    inertia::flash("toast", "Menu item removed.")?;

    Ok(Redirect::to(format!("/admin/menus?menu={menu}")))
}

/// Removes `item` (and its submenu) as `user`. Returns the menu it was in.
pub async fn remove(user: &User, item: MenuItem) -> laravel::Result<String> {
    let (label, menu) = (item.label.clone(), item.menu.clone());
    item.delete().await?;

    changed(
        user,
        "menu.item_removed",
        format!("Removed “{label}” from the {}", menu_name(&menu)),
    )
    .await;

    Ok(menu)
}

/// Where the item links: a page that exists, or a safe URL.
async fn link(input: &MenuItemInput) -> laravel::Result<(Option<u64>, Option<String>)> {
    if let Some(page_id) = input.page_id {
        let page = CmsPage::on_site()
            .find(page_id)
            .await?
            .filter(|page| !page.is_trashed());
        if page.is_none() {
            invalid!(page_id => "Choose a page that exists.");
        }

        return Ok((Some(page_id), None));
    }

    let url = input.url.as_deref().unwrap_or_default().trim();
    if !is_safe_url(url) {
        invalid!(url => "Choose a page, or enter a link starting with /, https:// or mailto:.");
    }

    Ok((None, Some(url.to_owned())))
}

/// The submenu `input` goes in: a top-level item of the same menu. Menus nest one level deep, so an
/// item with a submenu of its own stays at the top.
async fn parent(input: &MenuItemInput, item: Option<&MenuItem>) -> laravel::Result<Option<u64>> {
    let Some(parent_id) = input.parent_id else {
        return Ok(None);
    };

    let parent = MenuItem::on_site().find(parent_id).await?;
    let fits = parent.is_some_and(|parent| {
        parent.menu == input.menu && parent.parent_id.is_none() && item.is_none_or(|item| item.id != parent.id)
    });
    if !fits {
        invalid!(parent_id => "Choose a top-level item of this menu.");
    }

    if let Some(item) = item
        && MenuItem::on_site()
            .filter(MenuItem::parent_id.eq(item.id))
            .count()
            .await?
            > 0
    {
        invalid!(parent_id => "This item has a submenu of its own, so it stays at the top level.");
    }

    Ok(Some(parent_id))
}

/// The chosen icon, if it's one the site bundles.
fn icon(input: &MenuItemInput) -> laravel::Result<Option<String>> {
    match input.icon.as_deref().map(str::trim).filter(|icon| !icon.is_empty()) {
        None => Ok(None),
        Some(icon) if content_icons::is_allowed(icon) => Ok(Some(icon.to_owned())),
        Some(_) => invalid!(icon => "Choose an icon from the list."),
    }
}

fn labels_json(labels: &BTreeMap<String, Option<String>>) -> Option<String> {
    let supported = cms_kernel::support::i18n::locales().supported();
    let labels: BTreeMap<&str, String> = labels
        .iter()
        .filter_map(|(locale, label)| Some((locale, label.as_deref()?.trim())))
        .filter(|(locale, label)| supported.contains(locale) && !label.is_empty())
        .map(|(locale, label)| (locale.as_str(), label.chars().take(80).collect()))
        .collect();

    (!labels.is_empty()).then(|| serde_json::to_string(&labels).unwrap_or_default())
}

pub fn menu_name(menu: &str) -> &'static str {
    match menu {
        "footer" => "footer menu",
        _ => "main menu",
    }
}

/// Records the change and refreshes every page showing the menus.
pub async fn changed(user: &User, event: &'static str, description: String) {
    Entry::new(event, description).by(user.id).record().await;

    if let Err(error) = content_cache::changed().await {
        laravel::report(error);
    }
    cms_kernel::emit!(ContentChanged {});
}
