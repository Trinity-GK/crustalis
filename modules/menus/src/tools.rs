//! The assistant's view of Admin → Menus.

use laravel::validation::Validate;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::MANAGE;
use crate::admin::menu_items::{self, MenuItemInput};
use crate::models::MenuItem;
use cms_kernel::models::User;
use cms_kernel::tools::{Effect, Tool, ToolFuture, args};

pub const TOOLS: &[Tool] = &[
    Tool {
        name: "menus_get",
        title: "Read the menus",
        description: "Returns the site's main and footer menus as edited under Admin → Menus: labels, links (to pages or addresses) and submenus.",
        input: r#"{"type":"object","properties":{}}"#,
        effect: Effect::Read,
        permission: Some(MANAGE),
        run: get,
    },
    Tool {
        name: "menus_add_item",
        title: "Add a menu link",
        description: "Adds a link at the end of the main or footer menu, or of a top-level item's submenu: to a page or post (page_id) or to an address (url: /path, https:// or mailto:). Optional labels per language. The site shows it at once.",
        input: r#"{"type":"object","properties":{"menu":{"type":"string","enum":["main","footer"]},"label":{"type":"string","maxLength":80},"labels":{"type":"object","description":"Labels in other languages, {locale: label}.","additionalProperties":{"type":"string"}},"page_id":{"type":"integer"},"url":{"type":"string","maxLength":2000},"parent_id":{"type":"integer","description":"A top-level item of the same menu, to go in its submenu."},"new_tab":{"type":"boolean"}},"required":["menu","label"]}"#,
        effect: Effect::Write,
        permission: Some(MANAGE),
        run: add,
    },
    Tool {
        name: "menus_remove_item",
        title: "Remove a menu link",
        description: "Removes a link (by its id from menus_get) from the menus, with its submenu.",
        input: r#"{"type":"object","properties":{"id":{"type":"integer"}},"required":["id"]}"#,
        effect: Effect::Remove,
        permission: Some(MANAGE),
        run: remove,
    },
];

fn add(user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let input: MenuItemInput = args(input)?;
        input.validate().await?;
        let item = menu_items::add(user, &input).await?;
        Ok(json!({ "added": { "id": item.id, "menu": item.menu, "label": item.label, "parent_id": item.parent_id } }))
    })
}

#[derive(Deserialize)]
struct Id {
    id: u64,
}

fn remove(user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let Id { id } = args(input)?;
        let item = MenuItem::on_site().find(id).await?.ok_or_else(|| laravel::abort(404))?;
        let label = item.label.clone();
        let menu = menu_items::remove(user, item).await?;
        Ok(json!({ "removed": label, "menu": menu }))
    })
}

fn get(_user: &User, _input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let items = MenuItem::on_site().order_by(MenuItem::position.asc()).get().await?;
        let mut menus = serde_json::Map::new();
        for item in &items {
            let entry = json!({
                "id": item.id,
                "label": item.label,
                "page_id": item.page_id,
                "url": item.url,
                "parent_id": item.parent_id,
                "new_tab": item.new_tab,
            });
            menus
                .entry(item.menu.clone())
                .or_insert_with(|| json!([]))
                .as_array_mut()
                .unwrap()
                .push(entry);
        }
        Ok(Value::Object(menus))
    })
}
