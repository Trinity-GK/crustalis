//! A subscriber's tags, set by hand from the list.

use laravel::inertia;
use laravel::prelude::*;

use crate::models::{Subscriber, Tag};

#[laravel::input]
#[validate(authenticated)]
pub struct TagsInput {
    #[serde(default)]
    #[validate(max_items(50), each(max_length(60)))]
    tags: Vec<String>,
}

pub async fn update(subscriber: Subscriber, Valid(input): Valid<TagsInput>) -> laravel::Result<Redirect> {
    Tag::set(&subscriber, &input.tags).await?;
    inertia::flash("toast", "Tags saved.")?;

    Ok(Redirect::back())
}
