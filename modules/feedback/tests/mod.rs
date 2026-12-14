//! The feedback module: "Was this helpful?", polls, one answer a day per visitor, live results.

use app::models::User;
use app::modules::feedback::models::{Answer, Vote};
use app::modules::feedback::site::PollVoted;
use app::testing::{set_module_setting, staff_with, sudo, with_module};
use cms_module_pages::models::Page;
use laravel::broadcast;
use laravel::db::{self, values};
use laravel::model::create;
use laravel::testing::prelude::*;

const BROWSER: &str = "Mozilla/5.0 (X11; Linux x86_64) Firefox/140.0";
const OTHER_BROWSER: &str = "Mozilla/5.0 (Macintosh) Safari/605.1.15";

const POLLS: &str = "Pick one.\n\n```poll\nquestion: Tea or coffee?\nchoices: Tea | Coffee | Water\n```\n\n```poll\nquestion: Which days?\nchoices: Mon | Wed | Fri\nmultiple: yes\nresults: staff\nkey: days\n```\n";

/// A token issued long enough ago to pass the honeypot's timing check.
fn form_token() -> String {
    let issued = laravel::now().timestamp().as_second() - 10;
    laravel::crypt::encrypt_string(&issued.to_string()).unwrap()
}

async fn post_with_polls() -> laravel::Result<Page> {
    create!(Page::factory().published().post() { slug: "polls", body: POLLS }).await
}

#[laravel::test]
async fn feedback_1_a_vote_counts_once_a_day_per_visitor_and_is_broadcast(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let post = post_with_polls().await?;
    let votes = format!("/feedback/pages/{}/polls/poll-1/votes", post.id);

    app.get("/blog/polls")
        .await
        .assert_inertia()
        .equals("sections.feedback.pageId", post.id)
        .equals("sections.feedback.polls.0.key", "poll-1")
        .equals("sections.feedback.polls.1.key", "days");

    // Before voting, a visitor doesn't see the results.
    app.get(format!("/feedback/pages/{}", post.id))
        .header("user-agent", BROWSER)
        .await
        .assert_ok()
        .assert_json_path("polls.0.mine", json!(null))
        .assert_json_path("polls.0.results", json!(null));

    app.post(&votes)
        .header("user-agent", BROWSER)
        .json(json!({ "choices": [1] }))
        .await
        .assert_redirect();
    broadcasts.assert_broadcasted_where::<PollVoted>(|event| event.channels == [format!("feedback.{}", post.id)]);

    // The same visitor again the same day is refused; another browser is someone else.
    app.post(&votes)
        .header("user-agent", BROWSER)
        .json(json!({ "choices": [0] }))
        .await
        .assert_invalid(&["choices"]);
    app.post(&votes)
        .header("user-agent", OTHER_BROWSER)
        .json(json!({ "choices": [1] }))
        .await
        .assert_redirect();

    app.get(format!("/feedback/pages/{}", post.id))
        .header("user-agent", BROWSER)
        .await
        .assert_json_path("polls.0.mine", json!([1]))
        .assert_json_path("polls.0.results.counts", json!([0, 2, 0]))
        .assert_json_path("polls.0.results.voters", 2);

    // Tomorrow the visitor's hash is new, so they may vote again.
    app.travel(1.days());
    app.post(&votes)
        .header("user-agent", BROWSER)
        .json(json!({ "choices": [0] }))
        .await
        .assert_redirect();
    assert_eq!(Vote::query().count().await?, 3);

    Ok(())
}

#[laravel::test]
async fn feedback_2_choices_must_fit_the_poll_and_staff_only_results_stay_hidden(
    app: Application,
) -> laravel::Result<()> {
    let post = post_with_polls().await?;
    let first = format!("/feedback/pages/{}/polls/poll-1/votes", post.id);
    let days = format!("/feedback/pages/{}/polls/days/votes", post.id);

    for choices in [json!([]), json!([0, 1]), json!([3])] {
        app.post(&first)
            .json(json!({ "choices": choices }))
            .await
            .assert_invalid(&["choices"]);
    }
    app.post(format!("/feedback/pages/{}/polls/nope/votes", post.id))
        .json(json!({ "choices": [0] }))
        .await
        .assert_not_found();

    // Several choices where the poll allows them, but the results are for staff.
    app.post(&days)
        .json(json!({ "choices": [2, 0, 2] }))
        .await
        .assert_redirect();
    assert_eq!(Vote::query().first().await?.unwrap().chosen(), [0, 2]);
    app.get(format!("/feedback/pages/{}", post.id))
        .await
        .assert_json_path("polls.1.mine", json!([0, 2]))
        .assert_json_path("polls.1.results", json!(null));

    let editor = staff_with(&["admin.access", "pages.view"]).await?;
    app.get(format!("/feedback/pages/{}", post.id))
        .acting_as(&editor)
        .await
        .assert_json_path("polls.1.results.counts", json!([1, 0, 1]));

    // A draft takes no votes.
    let draft = create!(Page::factory() { body: POLLS }).await?;
    app.post(format!("/feedback/pages/{}/polls/poll-1/votes", draft.id))
        .json(json!({ "choices": [0] }))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn feedback_3_an_account_votes_once(app: Application) -> laravel::Result<()> {
    let post = post_with_polls().await?;
    let reader = User::factory().create().await?;
    let votes = format!("/feedback/pages/{}/polls/poll-1/votes", post.id);

    app.post(&votes)
        .acting_as(&reader)
        .json(json!({ "choices": [0] }))
        .await
        .assert_redirect();
    app.travel(2.days());
    app.post(&votes)
        .acting_as(&reader)
        .header("user-agent", OTHER_BROWSER)
        .json(json!({ "choices": [1] }))
        .await
        .assert_invalid(&["choices"]);
    assert_eq!(Vote::query().first().await?.unwrap().user_id, Some(reader.id));

    Ok(())
}

#[laravel::test]
async fn feedback_4_visitors_say_whether_a_page_helped(app: Application) -> laravel::Result<()> {
    let post = create!(Page::factory().published().post() { slug: "guide" }).await?;
    let page = create!(Page::factory().published() { slug: "about" }).await?;
    let answers = format!("/feedback/pages/{}/answers", post.id);

    app.get("/blog/guide")
        .await
        .assert_inertia()
        .equals("sections.feedback.asks", true);
    // Pages don't ask until the settings say so.
    app.get("/pages/about")
        .await
        .assert_inertia()
        .missing("sections.feedback");
    app.post(format!("/feedback/pages/{}/answers", page.id))
        .json(json!({ "helpful": true, "form_token": form_token() }))
        .await
        .assert_not_found();

    // A bot filling the hidden field is turned away.
    app.post(&answers)
        .json(json!({ "helpful": true, "website": "spam", "form_token": form_token() }))
        .await
        .assert_invalid(&["form_token"]);

    app.post(&answers)
        .header("user-agent", BROWSER)
        .json(json!({ "helpful": false, "comment": "  The prices are missing.  ", "form_token": form_token() }))
        .await
        .assert_redirect();
    app.post(&answers)
        .header("user-agent", BROWSER)
        .json(json!({ "helpful": true, "form_token": form_token() }))
        .await
        .assert_invalid(&["helpful"]);
    app.get(format!("/feedback/pages/{}", post.id))
        .header("user-agent", BROWSER)
        .await
        .assert_json_path("answered", true);

    let answer = Answer::query().first().await?.unwrap();
    assert_eq!(
        (answer.helpful, answer.comment.as_deref()),
        (false, Some("The prices are missing."))
    );

    // A page's own switch wins over its type's setting.
    db::table("page_fields")
        .insert(values! { page_id: page.id, module: "feedback", key: "feedback", value: "on" })
        .await?;
    app.get("/pages/about")
        .await
        .assert_inertia()
        .equals("sections.feedback.asks", true);
    set_module_setting("feedback", "post", "0").await?;
    app.post(&answers)
        .header("user-agent", OTHER_BROWSER)
        .json(json!({ "helpful": true, "form_token": form_token() }))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn feedback_5_staff_see_the_least_helpful_pages_and_the_polls(app: Application) -> laravel::Result<()> {
    let editor = staff_with(&["admin.access", "pages.view"]).await?;
    let customer = User::factory().create().await?;
    let liked = create!(Page::factory().published().post() { title: "Liked" }).await?;
    let disliked = post_with_polls().await?;
    for (page, voter, helpful, comment) in [
        (&liked, "a", true, None),
        (&liked, "b", true, None),
        (&disliked, "a", false, Some("Too short")),
        (&disliked, "b", true, None),
    ] {
        create!(Answer {
            site_id: page.site_id,
            page_id: page.id,
            helpful: helpful,
            comment: comment.map(str::to_owned),
            locale: "en",
            voter: voter,
        })
        .await?;
    }
    create!(Vote {
        site_id: disliked.site_id,
        page_id: disliked.id,
        poll: "poll-1",
        choices: "[2]",
        voter: "a"
    })
    .await?;

    app.get("/admin/feedback")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .component("admin/feedback/Index")
        .equals("pages.0.id", disliked.id)
        .equals("pages.0.notHelpful", 1)
        .equals("pages.0.comments.0.comment", "Too short")
        .equals("pages.1.id", liked.id)
        .equals("polls.0.poll.question", "Tea or coffee?")
        .equals("polls.0.results.counts", json!([0, 0, 1]))
        .equals("polls.1.results.voters", 0);
    app.get("/admin/feedback").await.assert_redirect_to("/login");
    app.get("/admin/feedback").acting_as(&customer).await.assert_forbidden();

    Ok(())
}

#[cfg(module = "accounts")]
#[laravel::test]
async fn feedback_6_answers_and_votes_are_in_the_export_and_go_with_the_account(
    app: Application,
) -> laravel::Result<()> {
    let user = create!(User::factory() { email: "ada@example.com", password: "Correct-Horse-42" }).await?;
    let post = post_with_polls().await?;
    app.post(format!("/feedback/pages/{}/polls/poll-1/votes", post.id))
        .acting_as(&user)
        .json(json!({ "choices": [2] }))
        .await
        .assert_redirect();
    app.post(format!("/feedback/pages/{}/answers", post.id))
        .acting_as(&user)
        .json(json!({ "helpful": true, "form_token": form_token() }))
        .await
        .assert_redirect();

    let response = app
        .get("/settings/account/export")
        .acting_as(&user)
        .with_session(sudo())
        .await;
    let data: serde_json::Value = serde_json::from_str(&response.text())?;
    assert_eq!(data["modules"]["feedback"]["votes"][0]["choices"], json!([2]));
    assert_eq!(data["modules"]["feedback"]["answers"][0]["helpful"], json!(true));

    app.delete("/settings/account")
        .acting_as(&user)
        .form([("password", "Correct-Horse-42")])
        .await
        .assert_redirect_to("/");
    assert_eq!((Answer::query().count().await?, Vote::query().count().await?), (0, 0));

    Ok(())
}

#[laravel::test(app = feedback_off)]
async fn feedback_7_switched_off_it_asks_nothing(app: Application) -> laravel::Result<()> {
    let post = post_with_polls().await?;

    app.get("/admin/feedback").await.assert_not_found();
    // No such route: the site's page addresses take only GET, hence a 405.
    app.post(format!("/feedback/pages/{}/polls/poll-1/votes", post.id))
        .json(json!({ "choices": [0] }))
        .await
        .assert_status(405);
    assert_eq!(Vote::query().count().await?, 0);
    app.get("/blog/polls")
        .await
        .assert_inertia()
        .missing("sections.feedback");

    Ok(())
}

fn feedback_off() -> Application {
    with_module("feedback", false).create()
}
