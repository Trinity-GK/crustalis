//! The example pages (`EXAMPLES_ENABLED`): off by default, staff-only in the admin, and each demo works.

use app::models::User;
use cms_module_media::models::Media;
use cms_module_pages::models::{Page, PageChange, PageRevision};
use app::modules::api::settings::ApiSettings;
use app::modules::examples::{ExampleAnnouncement, ExampleChatMessage, ExampleClicked, ExampleMessage};
use app::testing::{set_module_setting, staff_with, sudo, with_module};
use laravel::broadcast;
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;

fn examples_off() -> Application {
    with_module("examples", false).create()
}

fn examples_on() -> Application {
    with_module("examples", true).create()
}

fn examples_on_with_reverb() -> Application {
    with_module("examples", true)
        .with_envs([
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

/// A role granted the module's permission next to a core one.
async fn announcer() -> laravel::Result<User> {
    staff_with(&["admin.access", "examples.announce"]).await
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
        ("/admin/examples/email", "admin/examples/Email"),
        ("/admin/examples/content", "admin/examples/Content"),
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
    // Sending to the public site takes the module's own permission, which editors don't hold.
    app.post("/admin/examples/messages")
        .acting_as(&editor)
        .json(json!({ "text": "Hi world", "everyone": true }))
        .await
        .assert_invalid(&["everyone"]);
    app.post("/admin/examples/messages")
        .acting_as(&announcer().await?)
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

/// A module's own API endpoint: the token needs the module's scope, staff must let the API write
/// to `examples`, and the token's owner must still hold the permission behind the scope.
#[laravel::test(app = examples_on)]
async fn ex_3b_a_module_adds_an_api_endpoint_with_its_own_scope(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let announcer = announcer().await?;
    let make_token = || {
        app.post("/settings/api-tokens")
            .acting_as(&announcer)
            .with_session(sudo())
            .form([("name", "Announcer"), ("abilities[]", "examples:announce"), ("expires_in_days", "7")])
    };

    // Writing is off until staff turn it on.
    make_token().await.assert_invalid(&["abilities"]);

    ApiSettings {
        writing: true,
        resources: vec!["examples".to_owned()],
        write_roles: vec![announcer.role.clone()],
        ..ApiSettings::default()
    }
    .save()
    .await?;
    let token = make_token()
        .await
        .session("api_token_created")
        .and_then(|token| token.as_str().map(str::to_owned))
        .expect("a token was created");
    let announce = |text: &str| {
        app.post("/api/v1/examples/announcements")
            .header("authorization", format!("Bearer {token}"))
            .json(json!({ "text": text }))
    };

    announce("From a script").await.assert_ok().assert_json_path("sent", "From a script");
    broadcasts.assert_broadcasted_where::<ExampleAnnouncement>(|event| {
        event.payload == json!({ "text": "From a script" })
    });
    announce("").await.assert_unprocessable().assert_header("content-type", "application/problem+json");
    // The API's write checks come with `v1`: a page on a website staff didn't list can't announce.
    announce("From a stranger's page")
        .header("origin", "https://elsewhere.example")
        .await
        .assert_forbidden();

    // A role staff take off the list can't write with the tokens it made.
    ApiSettings {
        writing: true,
        resources: vec!["examples".to_owned()],
        write_roles: vec!["admin".to_owned()],
        ..ApiSettings::default()
    }
    .save()
    .await?;
    announce("Still here?")
        .await
        .assert_forbidden()
        .assert_json_path("detail", "Your role may no longer write through the API on this site.");

    // Turning writing off stops the token at once; it still exists.
    ApiSettings {
        writing: false,
        resources: vec!["examples".to_owned()],
        write_roles: vec![announcer.role.clone()],
        ..ApiSettings::default()
    }
    .save()
    .await?;
    announce("Again")
        .await
        .assert_forbidden()
        .assert_json_path("detail", "This site doesn't allow writing examples through the API.");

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
        .has_count("history", 2)
        .equals("history.0.text", "Hello, Eddie")
        .equals("history.1.userId", eddie.id);

    broadcasts.assert_broadcasted_where::<ExampleChatMessage>(|event| {
        event.channels == ["presence-examples.chat"]
            && event.payload["message"]["text"] == "Hello, Eddie"
            && event.socket.as_deref() == Some("1.2")
            // Published right away: a queued broadcast waits for the worker's next poll.
            && !event.queued
    });

    Ok(())
}

#[cfg(module = "accounts")]
#[laravel::test(app = examples_on)]
async fn ex_8_the_roles_editor_offers_the_modules_permission(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;

    app.get("/admin/roles/create")
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_inertia()
        .contains(
            "permissions",
            json!({
                "key": "examples.announce",
                "label": "Send example announcements to the public site",
                "module": "Examples",
            }),
        );
    app.post("/admin/roles")
        .acting_as(&admin)
        // Changing roles asks for the password again.
        .with_session(sudo())
        .json(json!({ "name": "Announcer", "key": "announcer", "permissions": ["admin.access", "examples.announce"] }))
        .await
        .assert_redirect();
    app.assert_database_has(
        "roles",
        json!({ "key": "announcer", "permissions": r#"["admin.access","examples.announce"]"# }),
    )
    .await;

    Ok(())
}

#[laravel::test(app = examples_on)]
async fn ex_9_staff_change_the_modules_settings(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;
    let editor = staff().await?;

    app.get("/admin/settings")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .contains("moduleSettings", json!({ "name": "examples", "title": "Examples" }));
    app.get("/admin/settings/modules/examples")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("admin/ModuleSettings")
        .equals("values", json!({ "intro": "", "recent_pages": 3 }))
        .equals("fields.1.kind", "number");
    app.get("/admin/settings/modules/examples")
        .acting_as(&editor)
        .await
        .assert_forbidden();
    app.get("/admin/settings/modules/nothing")
        .acting_as(&admin)
        .await
        .assert_not_found();

    app.put("/admin/settings/modules/examples")
        .acting_as(&admin)
        .json(json!({ "values": { "intro": "Hello", "recent_pages": 99 } }))
        .await
        .assert_invalid(&["values.recent_pages"]);
    app.put("/admin/settings/modules/examples")
        .acting_as(&admin)
        .json(json!({ "values": { "intro": "  Try everything below.  ", "recent_pages": 1 } }))
        .await
        .assert_redirect();

    app.assert_database_has(
        "settings",
        json!({ "key": "examples.intro", "value": "Try everything below." }),
    )
    .await;
    app.assert_database_has(
        "audit_logs",
        json!({ "event": "module_settings.updated", "actor_id": admin.id }),
    )
    .await;
    app.get("/examples")
        .await
        .assert_inertia()
        .equals("intro", "Try everything below.");

    Ok(())
}

#[laravel::test(app = examples_on)]
async fn ex_9_the_public_page_reads_the_saved_intro(app: Application) -> laravel::Result<()> {
    set_module_setting("examples", "intro", "Hi there").await?;

    app.get("/examples").await.assert_inertia().equals("intro", "Hi there");

    Ok(())
}

// --- Checks --------------------------------------------------------------------------------------

fn examples_in_production() -> Application {
    with_module("examples", true).with_env("APP_DEBUG", "false").create()
}

#[laravel::test(app = examples_in_production)]
async fn ex_10_demos_without_debug_are_flagged_by_doctor_and_on_system(app: Application) -> laravel::Result<()> {
    app.command("doctor")
        .await
        .assert_output_contains("⚠ Module examples: EXAMPLES_ENABLED is on without APP_DEBUG");

    let admin = User::factory().admin().with_two_factor().create().await?;
    app.get("/admin/system")
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_inertia()
        .satisfies("checks", |checks: Vec<serde_json::Value>| {
            checks.iter().any(|check| {
                check["module"] == "examples"
                    && check["level"] == "warning"
                    && check["message"].as_str().is_some_and(|m| m.contains("APP_DEBUG"))
            })
        });

    Ok(())
}

#[laravel::test(app = examples_off)]
async fn ex_10_a_switched_off_module_is_only_noted(app: Application) {
    app.command("doctor")
        .await
        .assert_output_contains("✓ Module examples: installed but switched off")
        .assert_output_missing("APP_DEBUG");
}

#[laravel::test]
async fn ex_13_a_module_block_renders_sanitized_in_page_bodies(app: Application) -> laravel::Result<()> {
    create!(Page::factory().published() {
        slug: "quotes",
        body: "```testimonial\nquote: <script>alert(1)</script> Great\nauthor: Ann\n```\n\n<figure class=\"examples-testimonial fixed\" onclick=\"x()\">y</figure>",
    })
    .await?;

    app.get("/pages/quotes")
        .await
        .assert_ok()
        .assert_inertia()
        .satisfies("bodyHtml", |html: String| {
            html.contains(r#"<figure class="examples-testimonial"><blockquote><p>&lt;script&gt;alert(1)&lt;/script&gt; Great</p></blockquote><figcaption>Ann</figcaption></figure>"#)
                && !html.contains("<script")
                && !html.contains("fixed")
                && !html.contains("onclick")
        });

    Ok(())
}

#[laravel::test]
async fn ex_14_page_fields_validate_save_and_reach_the_site(app: Application) -> laravel::Result<()> {
    let editor = staff().await?;
    let page = create!(Page::factory().published() { slug: "fielded" }).await?;
    let save = |fields: serde_json::Value| {
        app.put(format!("/admin/pages/{}", page.id)).acting_as(&editor).json(json!({
            "title": page.title,
            "slug": page.slug,
            "body": page.body,
            "status": "published",
            "fields": fields,
        }))
    };

    save(json!({ "examples": { "subtitle": "x".repeat(256), "tone": "loud", "featured": "yes" } }))
        .await
        .assert_invalid(&["fields.examples.subtitle", "fields.examples.tone", "fields.examples.featured"]);

    save(json!({ "examples": { "subtitle": "Hello", "tone": "bold", "featured": true } }))
        .await
        .assert_redirect();
    app.assert_database_has(
        "page_fields",
        json!({ "page_id": page.id, "module": "examples", "key": "tone", "value": "bold" }),
    )
    .await;

    app.get(format!("/admin/pages/{}/edit", page.id))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .satisfies("fieldSections", |sections: Vec<serde_json::Value>| {
            sections.iter().any(|section| section["module"] == "examples")
        })
        .equals("fieldValues.examples.subtitle", "Hello");

    app.get("/pages/fielded")
        .await
        .assert_inertia()
        .equals("fields.examples.subtitle", "Hello")
        .equals("fields.examples.featured", true)
        .equals("fields.examples.tone", "bold");

    // A save without the module's section keeps what was saved.
    save(json!({})).await.assert_redirect();
    app.get("/pages/fielded").await.assert_inertia().equals("fields.examples.tone", "bold");

    // So does a field the form didn't send (a form opened before the module added it).
    save(json!({ "examples": { "subtitle": "Hi" } })).await.assert_redirect();
    app.get("/pages/fielded")
        .await
        .assert_inertia()
        .equals("fields.examples.subtitle", "Hi")
        .equals("fields.examples.tone", "bold")
        .equals("fields.examples.featured", true);

    Ok(())
}

#[laravel::test]
async fn ex_14_page_fields_wait_for_approval_and_come_back_with_a_revision(app: Application) -> laravel::Result<()> {
    let writer = staff_with(&["admin.access", "pages.view", "pages.edit"]).await?;
    let publisher = staff().await?;
    let page = create!(Page::factory().published() { slug: "approved" }).await?;
    let save = |user: &User, tone: &str| {
        app.put(format!("/admin/pages/{}", page.id)).acting_as(user).json(json!({
            "title": page.title,
            "slug": page.slug,
            "body": page.body,
            "status": "published",
            "fields": { "examples": { "tone": tone } },
        }))
    };

    save(&publisher, "bold").await.assert_redirect();
    save(&writer, "calm").await.assert_redirect();
    app.get("/pages/approved")
        .await
        .assert_inertia()
        .equals("fields.examples.tone", "bold");

    let change = PageChange::first_where(PageChange::page_id.eq(page.id)).await?.unwrap();
    app.post(format!("/admin/page-changes/{}/approval", change.id))
        .acting_as(&publisher)
        .await
        .assert_redirect();
    app.get("/pages/approved")
        .await
        .assert_inertia()
        .equals("fields.examples.tone", "calm");

    // The revision taken when the change went live brings the earlier value back.
    let revision = PageRevision::query()
        .filter(PageRevision::page_id.eq(page.id))
        .order_by(PageRevision::id.desc())
        .first()
        .await?
        .unwrap();
    app.put(format!("/admin/pages/{}/revisions/{}", page.id, revision.id))
        .acting_as(&publisher)
        .await
        .assert_redirect();
    app.get("/pages/approved")
        .await
        .assert_inertia()
        .equals("fields.examples.tone", "bold");

    Ok(())
}

#[laravel::test]
async fn ex_15_fields_of_a_removed_module_are_ignored(app: Application) -> laravel::Result<()> {
    let page = create!(Page::factory().published() { slug: "leftovers" }).await?;
    for (module, key, value) in [("gone", "colour", "red"), ("examples", "retired", "1"), ("examples", "tone", "neon")] {
        db::table("page_fields")
            .insert(db::values! { page_id: page.id, module: module, key: key, value: value })
            .await?;
    }

    app.get("/pages/leftovers")
        .await
        .assert_inertia()
        .satisfies("fields", |fields: serde_json::Value| {
            fields.get("gone").is_none()
                && fields["examples"].get("retired").is_none()
                && fields["examples"]["tone"] == "calm"
        });

    Ok(())
}

// --- Admin → Modules -----------------------------------------------------------------------------

#[laravel::test(app = examples_in_production)]
async fn ex_11_the_modules_page_describes_each_module(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;

    app.get("/admin/modules")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("admin/Modules")
        // The page's own list must not shadow the shared `modules` props the sidebar reads.
        .equals("modules.examples.enabled", true)
        .satisfies("installed", |modules: Vec<serde_json::Value>| {
            let Some(examples) = modules.iter().find(|module| module["name"] == "examples") else {
                return false;
            };
            examples["enabled"] == true
                && examples["version"] == "1.0.0"
                && examples["cms"] == ">=2.0.0, <3.0.0"
                && examples["env"] == serde_json::json!(["EXAMPLES_ENABLED"])
                && examples["hasSettings"] == true
                && examples["permissions"][0]["key"] == "examples.announce"
                && examples["checks"][0]["level"] == "warning"
        });

    Ok(())
}

#[laravel::test(app = examples_off)]
async fn ex_11_a_switched_off_module_is_listed_as_off(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;

    app.get("/admin/modules")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .satisfies("installed", |modules: Vec<serde_json::Value>| {
            modules
                .iter()
                .find(|module| module["name"] == "examples")
                .is_some_and(|examples| examples["enabled"] == false && examples["checks"][0]["level"] == "note")
        });

    Ok(())
}

#[laravel::test(app = examples_on)]
async fn ex_11_the_modules_page_needs_system_manage(app: Application) -> laravel::Result<()> {
    let editor = staff().await?;

    app.get("/admin/modules").acting_as(&editor).await.assert_forbidden();

    Ok(())
}

/// CHECK-8: a module's content checks are listed with the core's.
#[laravel::test(app = examples_on)]
async fn examples_content_check_joins_the_editors_checks(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;

    let response = app
        .post("/admin/content-checks")
        .acting_as(&editor)
        .json(json!({ "title": "About", "excerpt": "Hi", "body": "Lorem ipsum dolor sit amet." }))
        .await
        .assert_ok()
        .json();

    assert_eq!(response["problems"][0]["rule"], "examples-placeholder");

    Ok(())
}

fn recipe(slug: &str) -> serde_json::Value {
    json!({
        "title": "Miso soup",
        "slug": slug,
        "excerpt": "Ten minutes.",
        "body": "Dissolve the **miso**.",
        "status": "published",
        "fields": { "serves": "2" },
    })
}

#[laravel::test(app = examples_on)]
async fn ex_7_a_module_adds_a_content_type(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;

    // Its admin screens and sidebar entry, for people who may view it.
    app.post("/admin/content/recipe")
        .acting_as(&admin)
        .json(recipe("miso-soup"))
        .await
        .assert_redirect_contains("/admin/content/recipe/");
    let item = Page::first_where(Page::slug.eq("miso-soup")).await?.unwrap();
    assert_eq!(item.content_type, "recipe");
    app.get("/admin/content/recipe")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("modules.pages.content_types.0.key", "recipe");
    let editor = staff().await?;
    app.get("/admin")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .has_count("modules.pages.content_types", 0);
    app.get("/admin/content/recipe").acting_as(&editor).await.assert_forbidden();

    // Its site addresses: the list and the item; its page address leads there.
    app.get("/recipes")
        .await
        .assert_inertia()
        .component("entries/Index")
        .equals("title", "Recipes")
        .equals("items.0.title", "Miso soup");
    app.get("/recipes/miso-soup").await.assert_ok().assert_see("miso");
    app.get("/pages/miso-soup").await.assert_redirect_to("/recipes/miso-soup");

    Ok(())
}

/// Like every content type, recipes are written and read over the API, fields and all.
#[laravel::test(app = examples_on)]
async fn ex_7b_a_module_content_type_works_over_the_api(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;
    ApiSettings {
        writing: true,
        resources: vec!["pages".to_owned()],
        ..ApiSettings::default()
    }
    .save()
    .await?;
    let token = "cms_recipes-script";
    create!(app::modules::api::models::PersonalAccessToken {
        user_id: admin.id,
        name: "Recipes",
        token_hash: app::support::fingerprint::sha256(token),
        prefix: "cms_reci",
        abilities: r#"["pages:read","pages:write"]"#,
    })
    .await?;
    let mut input = recipe("api-soup");
    input.as_object_mut().unwrap().remove("status");

    let created = app
        .post("/api/v1/content/recipe")
        .header("authorization", format!("Bearer {token}"))
        .json(input)
        .await;
    created
        .assert_created()
        .assert_json_path("type", "recipe")
        .assert_json_path("status", "draft")
        .assert_json_path("fields.serves", "2");
    app.get("/api/v1/content/recipe")
        .header("authorization", format!("Bearer {token}"))
        .await
        .assert_ok()
        .assert_json_path("items.0.slug", "api-soup");

    Ok(())
}

#[laravel::test(app = examples_off)]
async fn ex_7_a_switched_off_modules_type_leaves_the_site(app: Application) -> laravel::Result<()> {
    create!(Page::factory().published() { slug: "miso-soup", content_type: "recipe" }).await?;

    app.get("/recipes").await.assert_not_found();
    app.get("/recipes/miso-soup").await.assert_not_found();
    // Its items keep their type rather than turning into pages.
    app.get("/pages/miso-soup").await.assert_not_found();

    Ok(())
}

async fn photo(name: &str) -> laravel::Result<Media> {
    create!(Media {
        disk: "public",
        directory: name.replace('.', ""),
        original_name: name,
        mime: "image/png",
        size: 10_i64,
        width: 800,
        height: 600,
        alt: "A bowl",
    })
    .await
}

/// TYPE-7: every field kind is checked, stored as typed JSON and shown on the site.
#[laravel::test(app = examples_on)]
async fn ex_16_field_kinds_are_checked_stored_and_shown(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;
    let bowl = photo("bowl.png").await?;
    let dashi = create!(Page::factory().published() { slug: "dashi", title: "Dashi", content_type: "recipe" }).await?;
    let page = Page::factory().published().create().await?;

    let mut input = recipe("miso-soup");
    input["fields"] = json!({
        "serves": "2",
        "minutes": "15",
        "vegetarian": true,
        "difficulty": "easy",
        "photos": [bowl.id],
        "related": [dashi.id],
        "source": "https://example.com/miso",
        "colour": "#1E40AF",
        "cost": { "amount": "1,25", "currency": "eur" },
        "tips": "Never **boil** the miso.",
    });
    app.post("/admin/content/recipe")
        .acting_as(&admin)
        .json(input.clone())
        .await
        .assert_redirect_contains("/admin/content/recipe/");

    let item = Page::first_where(Page::slug.eq("miso-soup")).await?.unwrap();
    let stored: serde_json::Value = serde_json::from_str(item.fields.as_deref().unwrap())?;
    assert_eq!(
        stored,
        json!({
            "serves": "2",
            "minutes": 15,
            "vegetarian": true,
            "difficulty": "easy",
            "photos": [bowl.id],
            "related": [dashi.id],
            "source": "https://example.com/miso",
            "colour": "#1e40af",
            "cost": { "amount": 125, "currency": "EUR" },
            "tips": "Never **boil** the miso.",
        })
    );

    app.get(format!("/admin/content/recipe/{}/edit", item.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("values.minutes", 15)
        .equals(format!("previews.media.{}.name", bowl.id).as_str(), "bowl.png")
        .equals(format!("previews.items.{}.title", dashi.id).as_str(), "Dashi");

    app.get("/recipes/miso-soup")
        .await
        .assert_inertia()
        .satisfies("typeFields", |fields: serde_json::Value| {
            let by_key = |key: &str| {
                fields
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|field| field["key"] == key)
                    .cloned()
                    .unwrap_or_default()
            };
            assert_eq!(by_key("difficulty")["value"], "Easy");
            assert_eq!(by_key("minutes")["value"], 15);
            assert_eq!(by_key("related")["value"][0]["url"], "/recipes/dashi");
            assert!(by_key("photos")["value"][0]["sources"]["src"].is_string());
            by_key("tips")["value"].as_str().unwrap().contains("<strong>boil</strong>")
        });

    // Each kind refuses what doesn't fit it.
    for (field, value) in [
        ("minutes", json!(0)),
        ("minutes", json!("a lot")),
        ("vegetarian", json!("maybe")),
        ("difficulty", json!("extreme")),
        ("photos", json!([999_999])),
        ("related", json!([page.id])),
        ("related", json!([item.id])),
        ("source", json!("javascript:alert(1)")),
        ("source", json!("//evil.example")),
        ("colour", json!("blue")),
        ("tips", json!("x".repeat(5001))),
    ] {
        let mut edit = input.clone();
        edit["fields"][field] = value;
        app.put(format!("/admin/content/recipe/{}", item.id))
            .acting_as(&admin)
            .json(edit)
            .await
            .assert_invalid(&[format!("fields.{field}").as_str()]);
    }

    // The photo counts as a use of the file in the media library.
    app.get("/admin/media")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("media.data.0.usages.0.label", "Miso soup");

    Ok(())
}

/// TYPE-8: a group field holds a list of entries, each checked field by field, shown on the site
/// and translated as a whole.
#[laravel::test(app = examples_on)]
async fn ex_18_group_fields_hold_checked_entries(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;
    let mut input = recipe("miso-soup");
    input["fields"]["ingredients"] = json!([
        { "amount": "2 tbsp", "ingredient": "Miso" },
        { "amount": "", "ingredient": "", "optional": false },
        { "ingredient": "Spring onion", "optional": true },
    ]);
    app.post("/admin/content/recipe")
        .acting_as(&admin)
        .json(input.clone())
        .await
        .assert_redirect_contains("/admin/content/recipe/");

    // The blank entry left in the form is dropped; empty values aren't stored.
    let item = Page::first_where(Page::slug.eq("miso-soup")).await?.unwrap();
    let stored: serde_json::Value = serde_json::from_str(item.fields.as_deref().unwrap())?;
    assert_eq!(
        stored["ingredients"],
        json!([
            { "amount": "2 tbsp", "ingredient": "Miso" },
            { "ingredient": "Spring onion", "optional": true },
        ])
    );

    app.get("/recipes/miso-soup")
        .await
        .assert_inertia()
        .satisfies("typeFields", |fields: Vec<serde_json::Value>| {
            let group = fields.iter().find(|field| field["key"] == "ingredients").unwrap();
            group["kind"] == "group"
                && group["value"][0][0]["value"] == "2 tbsp"
                && group["value"][1][0]["value"] == "Spring onion"
                && group["value"][1][1]["kind"] == "toggle"
        });

    // Errors name the entry and the field; whole-group problems name the group.
    for (ingredients, key) in [
        (json!([{ "amount": "1" }]), "fields.ingredients.0.ingredient"),
        (json!([{ "ingredient": "Salt", "spice": "lots" }]), "fields.ingredients.0.spice"),
        (json!([{ "ingredient": "x".repeat(121) }]), "fields.ingredients.0.ingredient"),
        (json!(["Salt"]), "fields.ingredients.0"),
        (json!("Salt"), "fields.ingredients"),
        (json!(vec![json!({ "ingredient": "Salt" }); 51]), "fields.ingredients"),
    ] {
        let mut edit = input.clone();
        edit["fields"]["ingredients"] = ingredients;
        app.put(format!("/admin/content/recipe/{}", item.id))
            .acting_as(&admin)
            .json(edit)
            .await
            .assert_invalid(&[key]);
    }

    // A translation has the whole group, with its own text.
    app.put(format!("/admin/pages/{}/translations/ja", item.id))
        .acting_as(&admin)
        .json(json!({
            "title": "味噌汁",
            "slug": "misoshiru",
            "body": "味噌を溶かす。",
            "fields": { "ingredients": [{ "amount": "大さじ2", "ingredient": "味噌" }] },
        }))
        .await
        .assert_redirect();
    app.get("/ja/recipes/misoshiru")
        .await
        .assert_inertia()
        .satisfies("typeFields", |fields: Vec<serde_json::Value>| {
            let group = fields.iter().find(|field| field["key"] == "ingredients").unwrap();
            group["value"].as_array().unwrap().len() == 1 && group["value"][0][1]["value"] == "味噌"
        });

    Ok(())
}

#[laravel::test(app = examples_on)]
async fn ex_17_a_module_offers_an_ai_tool(_app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;
    for (slug, fields) in [
        ("slow-stew", r#"{"minutes":180}"#),
        ("miso", r#"{"minutes":10,"vegetarian":true}"#),
        ("toast", r#"{"minutes":5}"#),
    ] {
        create!(Page::factory() { content_type: "recipe", slug: slug, fields: Some(fields.to_owned()) }).await?;
    }
    let config = laravel::config();
    let find = |args: serde_json::Value| app::tools::call(&admin, &config, false, "examples_recipes_find", args);

    let quick = find(json!({ "max_minutes": 30 })).await.unwrap();
    let minutes: Vec<i64> = quick["recipes"].as_array().unwrap().iter().map(|r| r["minutes"].as_i64().unwrap()).collect();
    assert_eq!(minutes, [5, 10]);
    let vegetarian = find(json!({ "vegetarian": true })).await.unwrap();
    assert_eq!(vegetarian["recipes"].as_array().unwrap().len(), 1);
    let refused = find(json!({ "spicy": true })).await.unwrap_err();
    assert!(refused.contains("spicy"), "{refused}");

    let editor = staff_with(&["admin.access"]).await?;
    assert!(app::tools::call(&editor, &config, false, "examples_recipes_find", json!({})).await.is_err());

    Ok(())
}

#[cfg(module = "notifications")]
#[laravel::test(app = examples_on)]
async fn ex_19_a_module_sends_a_notice(app: Application) -> laravel::Result<()> {
    use app::modules::notifications::models::Notification;

    let staff = staff_with(&["admin.access"]).await?;

    app.post("/admin/examples/notices")
        .acting_as(&staff)
        .await
        .assert_redirect();

    let mine = Notification::query().filter(Notification::user_id.eq(staff.id)).get().await?;
    assert_eq!(mine.len(), 1);
    assert_eq!(mine[0].kind, "examples.test");
    assert!(mine[0].view("en").text.contains(&staff.name));

    Ok(())
}
