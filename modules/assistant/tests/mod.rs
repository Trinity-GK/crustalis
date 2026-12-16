//! The assistant: offered only to staff with `assistant.use` once the ai module's provider is set
//! up; it runs the MCP tools as the person, reading at once and changing nothing until they
//! approve; conversations are private to their person, kept for a while and in their data; and
//! staff with `assistant.manage` keep the site's workflows.

use app::models::{AuditLog, User};
use app::support::i18n;
use app::testing::{set_module_setting, staff_with, with_module};
use cms_module_assistant::models::{AssistantConversation, AssistantWorkflow};
use cms_module_pages::models::Page;
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

async fn set_up_anthropic() -> laravel::Result<()> {
    set_module_setting("ai", "api_key", &laravel::crypt::encrypt_string("sk-ant-test")?).await
}

async fn admin() -> laravel::Result<User> {
    User::factory().admin().with_two_factor().create().await
}

fn says(text: &str) -> Value {
    json!({
        "content": [{ "type": "text", "text": text }],
        "stop_reason": "end_turn",
        "usage": { "input_tokens": 100, "output_tokens": 20 },
    })
}

fn calls(id: &str, name: &str, input: Value) -> Value {
    json!({
        "content": [
            { "type": "text", "text": "On it." },
            { "type": "tool_use", "id": id, "name": name, "input": input },
        ],
        "stop_reason": "tool_use",
        "usage": { "input_tokens": 100, "output_tokens": 20 },
    })
}

fn create_page() -> Value {
    calls(
        "toolu_1",
        "content_create",
        json!({ "title": "Opening hours", "body": "Nine to five, every day but Sunday." }),
    )
}

fn message(text: &str) -> Value {
    json!({ "text": text, "path": "/admin/pages", "page_title": "Pages" })
}

async fn conversation_of(user: &User) -> laravel::Result<AssistantConversation> {
    Ok(AssistantConversation::of(user.id).first().await?.expect("a conversation"))
}

#[laravel::test]
async fn assistant_1_nothing_shows_until_a_provider_is_set_up(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;

    app.get("/admin")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .missing("modules.assistant.ready");
    app.post("/admin/assistant/conversations")
        .acting_as(&admin)
        .json(message("Hello"))
        .await
        .assert_not_found();

    set_up_anthropic().await?;
    app.get("/admin")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("modules.assistant.ready", true);

    Ok(())
}

#[laravel::test]
async fn assistant_2_only_staff_with_assistant_use_ask(app: Application) -> laravel::Result<()> {
    set_up_anthropic().await?;
    let http = client::fake().with("api.anthropic.com/*", says("Hello."));
    let editor = User::factory().editor().with_two_factor().create().await?;
    let customer = User::factory().create().await?;

    app.get("/admin")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .missing("modules.assistant.ready");
    app.post("/admin/assistant/conversations")
        .acting_as(&editor)
        .json(message("Hello"))
        .await
        .assert_forbidden();
    app.post("/admin/assistant/conversations")
        .acting_as(&customer)
        .json(message("Hello"))
        .await
        .assert_forbidden();
    http.assert_sent_count(0);

    let writer = staff_with(&["admin.access", "assistant.use"]).await?;
    app.post("/admin/assistant/conversations")
        .acting_as(&writer)
        .json(message("Hello"))
        .await
        .assert_ok()
        .assert_json_path("messages.1.text", "Hello.");

    Ok(())
}

#[laravel::test(app = assistant_off)]
async fn assistant_3_the_module_can_be_switched_off(app: Application) -> laravel::Result<()> {
    set_up_anthropic().await?;
    let admin = admin().await?;

    app.post("/admin/assistant/conversations")
        .acting_as(&admin)
        .json(message("Hello"))
        .await
        .assert_not_found();
    app.get("/admin/assistant/workflows")
        .acting_as(&admin)
        .await
        .assert_not_found();

    Ok(())
}

fn assistant_off() -> Application {
    with_module("assistant", false).create()
}

#[laravel::test]
async fn assistant_4_reading_runs_at_once_with_the_mcp_tools(app: Application) -> laravel::Result<()> {
    set_up_anthropic().await?;
    let http = client::fake().with(
        "api.anthropic.com/*",
        client::sequence()
            .push(calls("toolu_1", "site_overview", json!({})))
            .push(says("The site has pages and posts.")),
    );
    let admin = admin().await?;

    app.post("/admin/assistant/conversations")
        .acting_as(&admin)
        .json(message("What can this site do?"))
        .await
        .assert_ok()
        .assert_json_path("title", "What can this site do?")
        .assert_json_path("messages.0.kind", "user")
        .assert_json_path("messages.1.text", "On it.")
        .assert_json_path("messages.2.kind", "step")
        .assert_json_path("messages.2.failed", false)
        .assert_json_path("messages.3.text", "The site has pages and posts.")
        .assert_json_path("changed", false);

    // The tools are the MCP server's, the page the person has open is named, and the tool's
    // answer goes back to the model.
    http.assert_sent(|request| {
        let data = request.data();
        let tools = data["tools"].as_array().cloned().unwrap_or_default();
        tools.iter().any(|tool| tool["name"] == "site_overview")
            && tools.iter().any(|tool| tool["name"] == "content_create")
            && data["system"][0]["text"].as_str().is_some_and(|text| text.contains("/admin/pages"))
    });
    http.assert_sent(|request| {
        request.data()["messages"][2]["content"][0]["type"] == "tool_result"
            && request.data()["messages"][2]["content"][0]["tool_use_id"] == "toolu_1"
    });
    let (used, _) = cms_module_ai::usage::this_month().await?;
    assert_eq!(used, 240, "each step counts against the month's budget");

    Ok(())
}

#[laravel::test]
async fn assistant_5_a_change_waits_for_approval_and_runs_as_the_person(app: Application) -> laravel::Result<()> {
    set_up_anthropic().await?;
    let _http = client::fake().with(
        "api.anthropic.com/*",
        client::sequence()
            .push(create_page())
            .push(says("I made a draft called Opening hours.")),
    );
    let admin = admin().await?;

    let response = app
        .post("/admin/assistant/conversations")
        .acting_as(&admin)
        .json(message("Add a page with our opening hours"))
        .await;
    response
        .assert_ok()
        .assert_json_path("pending.0.tool", "content_create")
        .assert_json_path("pending.0.title", "Create a page or post")
        .assert_json_path("pending.0.arguments.title", "Opening hours");
    assert_eq!(Page::query().count().await?, 0, "nothing changes before approval");

    let conversation = conversation_of(&admin).await?;
    app.post(format!("/admin/assistant/conversations/{}/confirmations", conversation.id))
        .acting_as(&admin)
        .json(json!({ "approve": true, "path": "/admin/pages" }))
        .await
        .assert_ok()
        .assert_json_path("changed", true)
        .assert_json_path("pending", json!([]))
        .assert_json_path("messages.3.text", "I made a draft called Opening hours.");

    let page = Page::query().first().await?.expect("the page");
    assert_eq!(page.title, "Opening hours");
    assert_eq!(page.author_id, Some(admin.id), "made as the person who approved it");
    let entry = AuditLog::query()
        .filter(AuditLog::subject_id.eq(page.id as i64))
        .filter(AuditLog::subject_type.eq("page"))
        .first()
        .await?
        .expect("audited");
    assert_eq!(entry.actor_id, Some(admin.id));
    assert!(
        entry.properties.as_ref().is_some_and(|properties| properties.to_string().contains("Assistant")),
        "{:?}",
        entry.properties
    );

    Ok(())
}

#[laravel::test]
async fn assistant_6_declining_changes_nothing_and_tells_the_model(app: Application) -> laravel::Result<()> {
    set_up_anthropic().await?;
    let http = client::fake().with(
        "api.anthropic.com/*",
        client::sequence().push(create_page()).push(says("All right, I left it.")),
    );
    let admin = admin().await?;

    app.post("/admin/assistant/conversations")
        .acting_as(&admin)
        .json(message("Add a page with our opening hours"))
        .await
        .assert_ok();
    let conversation = conversation_of(&admin).await?;
    app.post(format!("/admin/assistant/conversations/{}/confirmations", conversation.id))
        .acting_as(&admin)
        .json(json!({ "approve": false }))
        .await
        .assert_ok()
        .assert_json_path("changed", false)
        .assert_json_path("messages.2.failed", true)
        .assert_json_path("messages.3.text", "All right, I left it.");

    assert_eq!(Page::query().count().await?, 0);
    http.assert_sent(|request| {
        request.data()["messages"][2]["content"][0]["is_error"] == true
            && request.data()["messages"][2]["content"][0]["content"]
                .as_str()
                .is_some_and(|text| text.contains("declined"))
    });
    app.post(format!("/admin/assistant/conversations/{}/confirmations", conversation.id))
        .acting_as(&admin)
        .json(json!({ "approve": true }))
        .await
        .assert_invalid(&["approve"]);

    Ok(())
}

#[laravel::test]
async fn assistant_7_the_person_can_only_do_what_they_may(app: Application) -> laravel::Result<()> {
    set_up_anthropic().await?;
    let http = client::fake().with(
        "api.anthropic.com/*",
        client::sequence()
            .push(calls("toolu_1", "users_list", json!({})))
            .push(says("I can't see the people.")),
    );
    let writer = staff_with(&["admin.access", "assistant.use"]).await?;

    app.post("/admin/assistant/conversations")
        .acting_as(&writer)
        .json(message("Who has an account?"))
        .await
        .assert_ok()
        .assert_json_path("messages.2.failed", true);

    // A tool the person's permissions don't allow isn't offered, and a call to it fails.
    http.assert_sent(|request| {
        request.data()["tools"]
            .as_array()
            .is_some_and(|tools| !tools.iter().any(|tool| tool["name"] == "users_list"))
    });
    http.assert_sent(|request| request.data()["messages"][2]["content"][0]["is_error"] == true);

    Ok(())
}

#[laravel::test]
async fn assistant_8_a_conversation_is_only_its_persons(app: Application) -> laravel::Result<()> {
    set_up_anthropic().await?;
    let _http = client::fake().with("api.anthropic.com/*", says("Hello."));
    let owner = admin().await?;
    let other = admin().await?;
    let conversation = create!(AssistantConversation::factory() { user_id: owner.id }).await?;
    let url = format!("/admin/assistant/conversations/{}", conversation.id);

    app.get(&url).acting_as(&owner).await.assert_ok().assert_json_path("messages.0.text", "Which drafts are waiting?");
    app.get(&url).acting_as(&other).await.assert_not_found();
    app.post(format!("{url}/messages"))
        .acting_as(&other)
        .json(message("Hello"))
        .await
        .assert_not_found();
    app.delete(&url).acting_as(&other).await.assert_not_found();

    app.delete(&url).acting_as(&owner).await.assert_status(204);
    assert!(AssistantConversation::find(conversation.id).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn assistant_9_a_new_message_declines_what_was_waiting(app: Application) -> laravel::Result<()> {
    set_up_anthropic().await?;
    let _http = client::fake().with(
        "api.anthropic.com/*",
        client::sequence().push(create_page()).push(says("Sure, something else then.")),
    );
    let admin = admin().await?;

    app.post("/admin/assistant/conversations")
        .acting_as(&admin)
        .json(message("Add a page with our opening hours"))
        .await
        .assert_ok();
    let conversation = conversation_of(&admin).await?;
    app.post(format!("/admin/assistant/conversations/{}/messages", conversation.id))
        .acting_as(&admin)
        .json(message("Actually, never mind"))
        .await
        .assert_ok()
        .assert_json_path("pending", json!([]))
        .assert_json_path("messages.4.text", "Sure, something else then.");

    assert_eq!(Page::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn assistant_10_works_with_openai_and_compatible_services(app: Application) -> laravel::Result<()> {
    set_module_setting("ai", "provider", "compatible").await?;
    set_module_setting("ai", "base_url", "http://localhost:11434").await?;
    set_module_setting("ai", "writing_model", "llama3.1").await?;
    let http = client::fake().with(
        "localhost:11434/*",
        client::sequence()
            .push(json!({
                "choices": [{
                    "finish_reason": "tool_calls",
                    "message": {
                        "content": null,
                        "tool_calls": [{
                            "id": "call_1",
                            "type": "function",
                            "function": { "name": "site_overview", "arguments": "{}" },
                        }],
                    },
                }],
                "usage": { "total_tokens": 50 },
            }))
            .push(json!({
                "choices": [{ "finish_reason": "stop", "message": { "content": "Pages and posts." } }],
                "usage": { "total_tokens": 50 },
            })),
    );
    let admin = admin().await?;

    app.post("/admin/assistant/conversations")
        .acting_as(&admin)
        .json(message("What can this site do?"))
        .await
        .assert_ok()
        .assert_json_path("messages.1.kind", "step")
        .assert_json_path("messages.2.text", "Pages and posts.");

    http.assert_sent(|request| {
        let data = request.data();
        request.url() == "http://localhost:11434/v1/chat/completions"
            && data["model"] == "llama3.1"
            && data["messages"][0]["role"] == "system"
            && data["tools"][0]["type"] == "function"
    });
    http.assert_sent(|request| {
        request.data()["messages"][3]["role"] == "tool" && request.data()["messages"][3]["tool_call_id"] == "call_1"
    });

    Ok(())
}

#[laravel::test]
async fn assistant_11_a_failed_provider_keeps_the_message(app: Application) -> laravel::Result<()> {
    set_up_anthropic().await?;
    let _http = client::fake().with("api.anthropic.com/*", 529);
    let admin = admin().await?;

    app.post("/admin/assistant/conversations")
        .acting_as(&admin)
        .json(message("Hello"))
        .await
        .assert_invalid(&["text"]);
    let conversation = conversation_of(&admin).await?;
    assert_eq!(conversation.turns.0.len(), 1, "the person's message is kept, to try again");

    app.post("/admin/assistant/conversations")
        .acting_as(&admin)
        .json(message("   "))
        .await
        .assert_invalid(&["text"]);

    Ok(())
}

#[laravel::test]
async fn assistant_12_staff_who_manage_workflows_keep_them(app: Application) -> laravel::Result<()> {
    let manager = staff_with(&["admin.access", "assistant.use", "assistant.manage"]).await?;
    let user = staff_with(&["admin.access", "assistant.use"]).await?;

    app.get("/admin/assistant/workflows").acting_as(&user).await.assert_forbidden();
    app.post("/admin/assistant/workflows")
        .acting_as(&manager)
        .json(json!({ "name": "Missing alt text", "instructions": "Find images without alt text and describe them." }))
        .await
        .assert_redirect();
    let workflow = AssistantWorkflow::on_site().first().await?.expect("saved");
    app.get("/admin/assistant/workflows")
        .acting_as(&manager)
        .await
        .assert_inertia()
        .component("admin/assistant/workflows/Index")
        .equals("workflows.0.name", "Missing alt text");

    app.put(format!("/admin/assistant/workflows/{}", workflow.id))
        .acting_as(&manager)
        .json(json!({ "name": "Alt text", "instructions": "Describe every image." }))
        .await
        .assert_redirect();
    assert_eq!(workflow.fresh().await?.unwrap().name, "Alt text");
    assert!(
        AuditLog::query()
            .filter(AuditLog::event.eq("assistant.workflow_updated"))
            .exists()
            .await?
    );

    app.delete(format!("/admin/assistant/workflows/{}", workflow.id))
        .acting_as(&manager)
        .await
        .assert_redirect();
    assert_eq!(AssistantWorkflow::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn assistant_13_a_workflow_starts_from_the_panel_with_its_instructions(app: Application) -> laravel::Result<()> {
    set_up_anthropic().await?;
    let http = client::fake().with("api.anthropic.com/*", says("Done."));
    let workflow = create!(AssistantWorkflow::factory() { name: "Weekly check" }).await?;
    let user = staff_with(&["admin.access", "assistant.use"]).await?;

    app.get("/admin")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("modules.assistant.workflows.0.name", "Weekly check");
    app.post("/admin/assistant/conversations")
        .acting_as(&user)
        .json(json!({ "workflow_id": workflow.id }))
        .await
        .assert_ok()
        .assert_json_path("title", "Run the workflow “Weekly check”:");

    http.assert_sent(|request| {
        request.data()["messages"][0]["content"]
            .as_str()
            .is_some_and(|text| text.contains("Find images in the media library without alt text"))
    });
    app.post("/admin/assistant/conversations")
        .acting_as(&user)
        .json(json!({ "workflow_id": workflow.id + 100 }))
        .await
        .assert_invalid(&["workflow_id"]);

    Ok(())
}

#[laravel::test]
async fn assistant_14_conversations_are_in_the_persons_data_and_go_with_them(_app: Application) -> laravel::Result<()> {
    let user = admin().await?;
    let conversation = create!(AssistantConversation::factory() { user_id: user.id }).await?;

    let data = app::modules::personal_data(&user).await?;
    assert_eq!(data["assistant"][0]["title"], "Which drafts are waiting?");

    app::modules::forget(&user).await?;
    assert!(AssistantConversation::find(conversation.id).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn assistant_15_old_conversations_are_pruned(app: Application) -> laravel::Result<()> {
    let user = admin().await?;
    let old = create!(AssistantConversation::factory() { user_id: user.id }).await?;
    let recent = create!(AssistantConversation::factory() { user_id: user.id }).await?;
    laravel::db::table("assistant_conversations")
        .filter(laravel::db::col("id").eq(old.id))
        .update(laravel::db::values! { updated_at: laravel::now().minus(31.days()).timestamp() })
        .await?;

    app.command("assistant:prune").await.assert_successful();

    assert!(AssistantConversation::find(old.id).await?.is_none());
    assert!(AssistantConversation::find(recent.id).await?.is_some());

    Ok(())
}

#[laravel::test]
async fn assistant_16_the_workflows_audit_entries_read_in_japanese(_app: Application) {
    for description in [
        "Added the assistant workflow “Weekly check”",
        "Changed the assistant workflow “Weekly check”",
        "Removed the assistant workflow “Weekly check”",
    ] {
        assert_ne!(i18n::translate("ja", description), description);
    }
}

#[laravel::test]
async fn assistant_17_a_long_conversation_stops_at_the_step_limit(app: Application) -> laravel::Result<()> {
    set_up_anthropic().await?;
    set_module_setting("assistant", "steps", "2").await?;
    let http = client::fake().with("api.anthropic.com/*", calls("toolu_1", "site_overview", json!({})));
    let admin = admin().await?;

    app.post("/admin/assistant/conversations")
        .acting_as(&admin)
        .json(message("Look around"))
        .await
        .assert_ok()
        .assert_json_path("messages.5.text", "I stopped after 2 steps. Say “go on” and I’ll continue.");
    http.assert_sent_count(2);

    Ok(())
}
