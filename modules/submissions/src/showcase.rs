//! Showcase data (`SeedHooks::showcase`): blog posts open to members, reviewed, with a few members'
//! entries waiting, live and sent back, so Admin → Submissions and a member's list look used.

use laravel::model::create;

use cms_kernel::models::User;
use cms_module_pages::models::{Page as Item, PageStatus};
use cms_module_pages::support::content_types::POST;

use crate::models::{State, Submission, SubmissionType};

const ENTRIES: &[(&str, &str, &str, State, Option<&str>)] = &[
    (
        "Five herbs that grow on any balcony",
        "five-herbs-for-a-balcony",
        "Basil, mint, chives, parsley and thyme need little more than a sunny rail and a deep pot.\n\n## Start small\n\nBuy young plants rather than seeds for the first year, and water in the morning.",
        State::Live,
        None,
    ),
    (
        "A weekend in the hills by train",
        "a-weekend-in-the-hills-by-train",
        "Two days, one backpack and no car: the route, where to sleep and what to eat on the way.",
        State::Waiting,
        None,
    ),
    (
        "Why our town needs a repair café",
        "why-our-town-needs-a-repair-cafe",
        "Every month, a room full of volunteers fixes toasters, bikes and jackets for free.",
        State::Returned,
        Some("Please add when and where the café meets, so readers can go."),
    ),
];

pub async fn fill() -> laravel::Result<()> {
    create!(SubmissionType {
        content_type: POST.key,
        open: true,
        review: true,
        per_day: SubmissionType::PER_DAY,
        open_limit: SubmissionType::OPEN_LIMIT,
    })
    .await?;

    let members = User::query()
        .filter(User::role.eq("user"))
        .order_by(User::id)
        .limit(3)
        .get()
        .await?;
    for (member, (title, slug, body, state, reason)) in members.iter().zip(ENTRIES) {
        let live = *state == State::Live;
        let item = create!(Item {
            author_id: member.id,
            content_type: POST.key,
            title: *title,
            slug: *slug,
            body: *body,
            status: match live {
                true => PageStatus::Published,
                false => PageStatus::Draft,
            },
            published_at: live.then(|| laravel::now().timestamp()),
        })
        .await?;
        create!(Submission {
            page_id: item.id,
            user_id: member.id,
            content_type: POST.key,
            state: *state,
            reason: reason.map(str::to_owned),
            sent_at: Some(laravel::now().timestamp()),
        })
        .await?;
    }
    Ok(())
}
