//! Live props: a counter that every open copy of the page reloads when anyone presses the button.
//! The whole realtime part is the `.live(...)` call; the Vue page has no WebSocket code at all.

use laravel::cache;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::modules::examples::ExampleClicked;

const KEY: &str = "examples:clicks";

pub async fn index() -> laravel::Result<Page> {
    Ok(inertia::render(
        "admin/examples/LiveProps",
        props! {
            clicks => inertia::lazy(count).live(inertia::on(&ExampleClicked { clicks: 0 })?),
        },
    ))
}

pub async fn store() -> laravel::Result<Redirect> {
    let clicks = cache::increment_or_add(KEY, 1, 7.days()).await?;

    crate::emit!(ExampleClicked {
        clicks: clicks.unsigned_abs()
    });

    Ok(redirect!(index))
}

async fn count() -> laravel::Result<u64> {
    Ok(cache::get::<u64>(KEY).await?.unwrap_or(0))
}
