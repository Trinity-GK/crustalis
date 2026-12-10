//! The shape of the site's menus as the site layout draws them (`modules.menus` in the shared props).
//! The menus module builds them; without it the layout shows a Home link.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SiteMenus {
    pub main: Vec<MenuLink>,
    pub footer: Vec<MenuLink>,
}

#[derive(Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MenuLink {
    pub label: String,
    pub url: String,
    /// Leaves the site (`http(s)` or `mailto`), so it's a plain link rather than an Inertia visit.
    pub external: bool,
    pub new_tab: bool,
    /// An icon shown before the label (`<Icon :name>`), from the menus module's `content_icons.json`.
    #[serde(default)]
    pub icon: Option<String>,
    /// The submenu: links listed under this one.
    pub children: Vec<MenuLink>,
}
