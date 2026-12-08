//! The example pages (`EXAMPLES_ENABLED`): off by default, staff-only in the admin, and each demo works.

use app::modules::examples::{ExampleAnnouncement, ExampleChatMessage, ExampleClicked, ExampleMessage};
use app::models::User;
use laravel::broadcast;
use laravel::testing::prelude::*;

fn examples_off() -> Application {
    app::testing::configure().with_env("EXAMPLES_ENABLED", "false").create()
}

fn examples_on() -> Application {
    app::testing::configure().with_env("EXAMPLES_ENABLED", "true").create()
}

fn examples_on_with_reverb() -> Application {
    app::testing::configure()
        .with_envs([
            ("EXAMPLES_ENABLED", "true"),
            ("BROADCAST_CONNECTION", "reverb"),
            ("REVERB_APP_ID", "cms"),
            ("REVERB_APP_KEY", "key"),
            ("REVERB_APP_SECRET", "secret"),
        ])
        .create()
}

async fn staff() -> laravel::Result<User> {
    User::factory().editor().with_two_factor().create().await
}

#[laravel::test(app = examples_off)]
async fn ex_1_examples_are_off_unless_enabled(app: Application) -> laravel::Result<()> {
    let editor = staff().await?;

    app.get("/examples").await.assert_not_found();
    app.get("/admin/examples").acting_as(&editor).await.assert_not_found();
    app.get("/admin")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("modules.examples.enabled", false);

    Ok(())
}

#[laravel::test(app = examples_on)]
async fn ex_1_every_example_page_opens_for_staff_only(app: Application) -> laravel::Result<()> {
    let editor = staff().await?;
    let customer = User::factory().create().await?;

    for (url, component) in [
        ("/admin/examples", "admin/examples/Index"),
        ("/admin/examples/clicks", "admin/examples/LiveProps"),
        ("/admin/examples/chat", "admin/examples/Chat"),
        ("/admin/examples/messages", "admin/examples/Events"),
        ("/admin/examples/presence", "admin/examples/Presence"),
        ("/admin/examples/signups/create", "admin/examples/Forms"),
        ("/admin/examples/http", "admin/examples/Http"),
        ("/admin/examples/interface", "admin/examples/Interface"),
    ] {
        app.get(url)
            .acting_as(&editor)
            .await
            .assert_inertia()
            .component(component);
        app.get(url).acting_as(&customer).await.assert_forbidden();
    }

    app.get("/admin/examples/nothing-here")
        .acting_as(&editor)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test(app = examples_on)]
async fn ex_2_the_public_example_renders_sanitized_markdown(app: Application) {
    let name = laravel::config().app.name.clone();

    // The title and description render on the server, for crawlers that don't run JavaScript.
    app.get("/examples")
        .await
        .assert_head()
        .title(&format!("Examples · {name}"))
        .has("description");

    app.get("/examples")
        .await
        .assert_inertia()
        .component("Examples")
        // The shared `links` prop (which SEO tags read) isn't shadowed by the page's own props.
        .has("links.site")
        .satisfies("markdown", |html: String| {
            html.contains("<strong>Markdown</strong>") && !html.contains("<script")
        });
}

#[laravel::test(app = examples_on)]
async fn ex_3_clicking_counts_and_refreshes_every_copy(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let editor = staff().await?;

    for _ in 0..2 {
        app.post("/admin/examples/clicks")
            .acting_as(&editor)
            .await
            .assert_redirect();
    }

    app.get("/admin/examples/clicks")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("clicks", 2);
    broadcasts.assert_broadcasted_where::<ExampleClicked>(|event| {
        event.channels == ["private-examples"] && event.payload["clicks"] == 2
    });

    Ok(())
}

#[laravel::test(app = examples_on)]
async fn ex_3_messages_go_to_staff_or_to_everyone(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let editor = staff().await?;

    app.post("/admin/examples/messages")
        .acting_as(&editor)
        .header("X-Socket-ID", "1.2")
        .json(json!({ "text": "Hi staff" }))
        .await
        .assert_redirect();
    app.post("/admin/examples/messages")
        .acting_as(&editor)
        .json(json!({ "text": "Hi world", "everyone": true }))
        .await
        .assert_redirect();
    app.post("/admin/examples/messages")
        .acting_as(&editor)
        .json(json!({ "text": "" }))
        .await
        .assert_invalid(&["text"]);

    broadcasts.assert_broadcasted_where::<ExampleMessage>(|event| {
        event.channels == ["private-examples"]
            && event.payload == json!({ "from": editor.name, "text": "Hi staff" })
            && event.socket.as_deref() == Some("1.2")
    });
    broadcasts.assert_broadcasted_where::<ExampleAnnouncement>(|event| {
        event.channels == ["announcements"] && event.payload == json!({ "text": "Hi world" })
    });

    Ok(())
}

#[laravel::test(app = examples_on)]
async fn ex_4_the_form_example_validates_with_its_rust_rules(app: Application) -> laravel::Result<()> {
    let editor = staff().await?;

    app.post("/admin/examples/signups")
        .acting_as(&editor)
        .json(json!({ "name": "", "email": "nope", "age": 7, "plan": "free", "terms": false }))
        .await
        .assert_invalid(&["name", "email", "age", "plan", "terms"]);

    app.post("/admin/examples/signups")
        .acting_as(&editor)
        .header("precognition", "true")
        .header("precognition-validate-only", "email")
        .json(json!({ "email": "ada@example.com" }))
        .await
        .assert_no_content();

    app.post("/admin/examples/signups")
        .acting_as(&editor)
        .json(json!({ "name": "Ada", "email": "ada@example.com", "age": 36, "plan": "team", "terms": true }))
        .await
        .assert_redirect();

    Ok(())
}

#[laravel::test(app = examples_on)]
async fn ex_5_the_typed_request_example_answers_json(app: Application) -> laravel::Result<()> {
    let editor = staff().await?;

    app.get("/admin/examples/clock?name=Ada")
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_json_path("greeting", "Hello, Ada, from Rust!");

    Ok(())
}

#[laravel::test(app = examples_on_with_reverb)]
async fn ex_6_only_staff_join_the_example_channels(app: Application) -> laravel::Result<()> {
    let editor = staff().await?;
    let customer = User::factory().create().await?;

    for channel in ["private-examples", "presence-examples.lobby", "presence-examples.chat"] {
        app.post("/broadcasting/auth")
            .acting_as(&editor)
            .form([("socket_id", "3.97"), ("channel_name", channel)])
            .await
            .assert_ok();
        app.post("/broadcasting/auth")
            .acting_as(&customer)
            .form([("socket_id", "3.97"), ("channel_name", channel)])
            .await
            .assert_forbidden();
    }

    Ok(())
}

#[laravel::test(app = examples_on)]
async fn ex_7_chat_keeps_history_and_tells_everyone_else(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let ada = staff().await?;
    let eddie = staff().await?;

    app.post("/admin/examples/chat")
        .acting_as(&ada)
        .header("X-Socket-ID", "1.2")
        .json(json!({ "text": "  Hello, Eddie  " }))
        .await
        .assert_ok()
        .assert_json_path("text", "Hello, Eddie")
        .assert_json_path("name", ada.name.as_str());
    app.post("/admin/examples/chat")
        .acting_as(&eddie)
        .json(json!({ "text": "Hi Ada" }))
        .await
        .assert_ok();
    app.post("/admin/examples/chat")
        .acting_as(&eddie)
        .json(json!({ "text": "" }))
        .await
        .assert_invalid(&["text"]);

    app.get("/admin/examples/chat")
        .acting_as(&eddie)
        .await
        .assert_inertia()
        .has_count("messages", 2)
        .equals("messages.0.text", "Hello, Eddie")
        .equals("messages.1.userId", eddie.id);

    broadcasts.assert_broadcasted_where::<ExampleChatMessage>(|event| {
        event.channels == ["presence-examples.chat"]
            && event.payload["message"]["text"] == "Hello, Eddie"
            && event.socket.as_deref() == Some("1.2")
            // Published right away: a queued broadcast waits for the worker's next poll.
            && !event.queued
    });

    Ok(())
}
