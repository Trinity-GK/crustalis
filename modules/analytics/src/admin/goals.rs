use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;

use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;

use crate::goals::{self, CLICK, FORM, Goal, MOST, PAGE};
use crate::page_views::totals;

#[laravel::input]
#[validate(authenticated)]
pub struct GoalInput {
    #[validate(required, max_length(100))]
    name: String,
    #[validate(required, one_of("page", "click", "form"))]
    kind: String,
    #[validate(required, max_length(255))]
    target: String,
}

pub async fn index() -> laravel::Result<Page> {
    let goals = goals::results(30).await?;
    let visitors = totals(30).await?.visitors;

    Ok(inertia::render(
        "admin/analytics/goals/Index",
        props! { goals, visitors },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<GoalInput>,
) -> laravel::Result<Redirect> {
    let target = input.target.trim();
    let valid = match input.kind.as_str() {
        PAGE => target.starts_with('/') && !target.contains(['?', '#', ' ']),
        CLICK => is_name(target) || is_address(target),
        FORM => is_name(target),
        _ => false,
    };
    if !valid {
        invalid!(target => match input.kind.as_str() {
            PAGE => "Enter a path on this site, starting with /.",
            CLICK => "Enter a link’s address, or a name in lowercase letters, numbers, - and _.",
            _ => "Enter the form’s slug, as in its address.",
        });
    }
    let goals = Goal::on_site().get().await?;
    if goals.len() as u64 >= MOST {
        invalid!(name => "A site can have up to 50 goals.");
    }
    if goals
        .iter()
        .any(|goal| goal.kind == input.kind && goal.target == target)
    {
        invalid!(target => "There’s a goal for this already.");
    }

    let goal = create!(Goal {
        name: input.name.trim(),
        kind: &input.kind,
        target: target
    })
    .await?;
    goals::changed().await?;
    Entry::new("analytics_goal.created", format!("Added goal “{}”", goal.name))
        .by(user.id)
        .on("analytics_goal", goal.id)
        .record()
        .await;

    inertia::flash("toast", "Goal added. It counts from now on.")?;
    Ok(redirect!(index))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, goal: Goal) -> laravel::Result<Redirect> {
    let (id, name) = (goal.id, goal.name.clone());
    goal.delete().await?;
    goals::changed().await?;
    Entry::new("analytics_goal.deleted", format!("Removed goal “{name}”"))
        .by(user.id)
        .on("analytics_goal", id)
        .record()
        .await;

    inertia::flash("toast", "Goal removed, with what it counted.")?;
    Ok(redirect!(index))
}

fn is_name(target: &str) -> bool {
    target.len() <= 64
        && target.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && target
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

fn is_address(target: &str) -> bool {
    (target.starts_with('/') || target.starts_with("https://") || target.starts_with("http://"))
        && !target.contains(char::is_whitespace)
}
