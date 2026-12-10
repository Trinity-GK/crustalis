//! Moving a menu item up or down among its neighbours (the top level, or its submenu).

use laravel::model::update;
use laravel::prelude::*;

use crate::admin::menu_items::{changed, menu_name};
use crate::models::MenuItem;
use cms_kernel::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct Move {
    #[validate(one_of("up", "down"))]
    direction: String,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    item: MenuItem,
    Valid(input): Valid<Move>,
) -> laravel::Result<Redirect> {
    let mut items: Vec<MenuItem> = MenuItem::of(&item.menu)
        .await?
        .into_iter()
        .filter(|other| other.parent_id == item.parent_id)
        .collect();
    let Some(index) = items.iter().position(|other| other.id == item.id) else {
        laravel::abort!(404);
    };

    let target = match input.direction.as_str() {
        "up" => index.checked_sub(1),
        _ => (index + 1 < items.len()).then_some(index + 1),
    };

    if let Some(target) = target {
        items.swap(index, target);

        // Renumber the neighbours, so positions stay 0, 1, 2… however they were before.
        for (position, mut other) in items.into_iter().enumerate() {
            let position = position as i64;
            if other.position != position {
                update!(other { position }).await?;
            }
        }

        changed(
            &user,
            "menu.reordered",
            format!("Reordered the {}", menu_name(&item.menu)),
        )
        .await;
    }

    Ok(Redirect::to(format!("/admin/menus?menu={}", item.menu)))
}
