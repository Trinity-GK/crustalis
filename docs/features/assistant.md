# Assistant

The `assistant` module puts an assistant in the admin's top bar, on every admin page. Staff ask in their own words, such as "which drafts haven't been changed in a month?", "translate this page into Japanese" or "find images without alt text and describe them", and it does the work. It runs on the provider set up for the [AI writing assistant](ai.md): Claude from Anthropic, OpenAI, or an OpenAI-compatible service such as Ollama on your own server.

It acts through the same tools an [AI assistant connected over MCP](../ai-assistants.md) gets, called inside the CMS as the person using it. So it can do only what that person may do, through the same permissions, publishing rules, approvals and content checks as the admin screens, and the audit log records each change as theirs, made through the assistant. **Nothing changes until they approve it.**

## Setting it up

1. Set up a provider under **Admin → Settings → AI** ([how](ai.md#setting-it-up)). Until one is set up, the assistant doesn't appear.
2. Grant **Use the assistant on admin pages** (`assistant.use`) to the roles that should have it, in **Admin → Roles**. Admins hold it already. Each request costs money, so no other role gets it by default.
3. Optionally, under **Admin → Settings → Assistant**, write **Instructions for the assistant**: the site's tone of voice, names to use, what to leave alone. They're added to every request.

## Using it

Press the sparkles button in the top bar, or **Ctrl+J** (**⌘J** on a Mac). A panel opens on the right; the page stays where it is.

- **Ask** in the box at the bottom and press **Enter** (**Shift+Enter** for a new line). The assistant knows which admin page you have open, so "this page" works.
- **Steps** it took show under its answer, by the tool's name ("Find pages and posts"), with a warning mark when one failed, for example because you may not do it.
- **Changes wait for you.** When the assistant wants to create, change or remove something, the panel shows **Approve these changes?** with each change. Open one to see exactly what it would send. **Approve** runs them as you and the assistant carries on; **Decline** tells it no, and it answers. Removals are shown in red. Writing a new message instead declines what was waiting.
- When a change is made, the page behind the panel reloads, so you see it at once.
- **New chat** starts over; the bin deletes the conversation. The panel keeps the conversation while you move between pages, and after a reload in the same tab.

Some things it does well: finding content by status, date or tag; writing search descriptions, excerpts and translations; fixing alt text across the media library; tidying menus and redirects; drafting a newsletter; reading the audit log, analytics and broken links. The [list of tools](../ai-assistants.md#what-an-assistant-can-do) is what it can reach, minus whatever the person's permissions rule out.

## Workflows

A workflow is a set of instructions saved once and started with one press from the assistant, on any page. Staff with **Manage the assistant's workflows** (`assistant.manage`) keep them under **Admin → Assistant workflows**: a **Name**, shown as the button, and **Instructions**, written as you'd tell a colleague. For example:

> **Weekly content check:** List drafts that haven't changed in 30 days, published pages with failing content checks, and broken links found this week. Then propose fixes for the content checks, one page at a time.

> **Translate this page:** Translate the page that's open into every language the site has, as drafts for review. Keep the Markdown and any blocks as they are.

A workflow runs with the permissions of whoever starts it, and asks them before changing anything, like any other request.

## Limits

- **Who:** staff with `assistant.use`. Each tool also checks the person's own permissions: a tool they may not use isn't offered, and one they may not use on a record fails.
- **Steps:** at most **Steps per request** tool calls (12) before the assistant stops and says so; "go on" continues.
- **Budget:** each step is a request to the provider and counts against the same monthly tokens as the writing assistant ([Limits](ai.md#limits)). With many modules installed, the tools' descriptions are a few thousand tokens per step; Anthropic caches them between steps.
- **Rate limit:** `ASSISTANT_PER_MINUTE` messages and approvals per person per minute (10).
- **Long answers from tools** are cut at 40,000 characters, so one long list can't spend the month's budget.
- **Privacy:** what you write, and what the tools it uses return, go to the provider. A conversation is visible only to the person who had it, is part of their data export, is deleted with their account, and is deleted `ASSISTANT_RETENTION_DAYS` (30) after its last message.

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `ASSISTANT_ENABLED` | `true` | Offer the assistant once a provider is set up |
| `ASSISTANT_PER_MINUTE` | `10` | Messages each person may send per minute |
| `ASSISTANT_RETENTION_DAYS` | `30` | Days a conversation is kept after its last message |
| **Instructions for the assistant** (Admin → Settings → Assistant) | empty | Added to every request |
| **Steps per request** (Admin → Settings → Assistant) | `12` | The most tool calls per request, 1 to 40 |

Remove it with `npm run module:remove assistant`. Its tables, `assistant_workflows` and `assistant_conversations`, stay.

## For developers

The loop is in `modules/assistant/src/agent.rs`. Each request asks the provider with the tools `cms_kernel::tools::offered` gives the person, runs reading tools at once with `cms_kernel::tools::call` (as the MCP server does, with the audit log's `via` set to "Assistant"), and asks again with their results. A turn with any tool whose `effect` isn't `Read` is kept in the conversation's `pending` until the person approves or declines it. The conversation stores every turn, so the model sees what it did before.

The ai module's `cms_module_ai::chat::converse` holds a conversation with tools for any module: Anthropic's `tools` and `tool_use` blocks, or OpenAI's `tools` and `tool_calls`, under the same monthly budget.

```rust
use cms_module_ai::chat::{Chat, ToolSpec, Turn, converse};

let reply = converse(&Chat {
    system: "You help staff look after the site.",
    turns: &[Turn::User { text: "Which pages are drafts?".into() }],
    tools: &[ToolSpec { name: "content_list".into(), description: "…".into(), input: schema }],
})
.await?;
for call in &reply.calls {
    // run it, then push reply.turn() and a Turn::Tools with the outcomes, and ask again
}
```

A module's tools reach the assistant as soon as the module offers them for MCP ([AI tools](../module-api.md#ai-tools)): there's nothing else to add.

```sh
cargo run -- assistant:prune   # delete conversations older than ASSISTANT_RETENTION_DAYS
```

The JSON endpoints, all under `/admin/assistant/conversations` and for the conversation's own person only: `POST /` starts one with `text` (or `workflow_id`), `path` and `page_title`; `GET /{id}` shows it; `POST /{id}/messages` adds a message; `POST /{id}/confirmations` with `approve: true` or `false` answers the waiting changes; `DELETE /{id}` deletes it. Each answers with the conversation as `AssistantConversationView`.
