//! The assistant's view of Admin → Menus.

use serde_json::{Value, json};

use crate::MANAGE;
use crate::models::MenuItem;
use cms_kernel::models::User;
use cms_kernel::tools::{Effect, Tool, ToolFuture};

pub const TOOLS: &[Tool] = &[Tool {
    name: "menus_get",
    title: "Read the menus",
    description: "Returns the site's main and footer menus as edited under Admin → Menus: labels, links (to pages or addresses) and submenus.",
    input: r#"{"type":"object","properties":{}}"#,
    effect: Effect::Read,
    permission: Some(MANAGE),
    run: get,
}];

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
