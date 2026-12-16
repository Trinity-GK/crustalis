# AI writing assistant

The `ai` module puts a writing assistant in the page and entry editors. It suggests a search description, a headline, a summary, a shorter or plainer body, or fixes spelling, using a model the site chooses: Claude from Anthropic, OpenAI, or an OpenAI-compatible service such as Ollama running on your own server, for sites that keep their text in-house.

[MCP](mcp.md) lets an outside assistant work in the CMS as you. This module is the other way round: a model inside the admin, one button at a time. The [assistant](assistant.md) module uses the same provider for an assistant on every admin page that does the work itself.

## Setting it up

Under **Admin → Settings → AI** (needs `settings.manage`):

| Setting | What to enter |
| --- | --- |
| **Provider** | Anthropic (Claude), OpenAI, or another OpenAI-compatible service |
| **API key** | The provider's key. It's stored encrypted with `APP_KEY` and never shown again: the field says it's saved, a blank field keeps it, and **Remove** deletes it. A local service such as Ollama needs none. |
| **Address** | Only for another service, such as `http://localhost:11434` for Ollama |
| **Model for rewriting** | Empty means Claude Sonnet 5.5 with Anthropic. OpenAI and other services need a model name, such as `llama3.1`. |
| **Model for short texts** | For search descriptions, headlines and summaries. Empty means Claude Haiku 5.5 with Anthropic, or the model for rewriting. |
| **Tokens a month** | The most the site may use each month, counting what's sent and received; `0` means no limit. 2,000,000 by default. |

Until a provider has what it needs (a key, or an address and a model), the assistant doesn't appear anywhere.

Then grant **Use the AI writing assistant** (`ai.use`) to the roles that should have it, in **Admin → Roles**. Admins hold it already. Each request costs money, so no other role gets it by default.

## In the editor

Below the editor, the **Writing assistant** panel has six buttons:

| Button | Suggests | For the field |
| --- | --- | --- |
| **Search description** | One or two sentences, at most 155 characters | Search description |
| **Headline** | A clear headline, at most 70 characters | Title |
| **Summary** | Two or three sentences | Excerpt |
| **Shorter** | The body about a third shorter | Body |
| **Plainer** | The body in plainer words and shorter sentences | Body |
| **Fix spelling** | The body with spelling, grammar and punctuation fixed, nothing else | Body |

Pressing one sends the page's current title and body, as they are in the form, and shows the suggestion. **Use this** puts it in the field; **Discard** drops it. Nothing is saved until you save the page, so a suggestion goes through the same approvals, locks and revisions as typing it yourself, and can be undone from the page's revisions.

The suggestion is in the page's own language. The model is told to add no facts, names or numbers, but check what it wrote before you save.

The panel's footer shows the tokens used this month.

## Limits

- **Who:** staff with `ai.use` who may edit the page.
- **Budget:** once the month's tokens are used, the buttons say so until the next month or until an admin raises the limit.
- **Rate limit:** `AI_PER_MINUTE` suggestions per person per minute (10).
- **Audit log:** each request is recorded as `ai.suggested`, with the page and the action, never the text.
- **Privacy:** only what the editor sees is sent, and only when someone presses a button. Nothing about visitors is ever sent.

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `AI_ENABLED` | `true` | Offer the assistant once a provider is set up |
| `AI_PER_MINUTE` | `10` | Suggestions each person may ask for per minute |

Remove it with `npm run module:remove ai`. Its `ai_usage` table stays.

## For developers

Other modules ask the same provider, under the same monthly budget, with `cms_module_ai::complete`:

```rust
use cms_module_ai::{Failure, Prompt, complete};

let answer = complete(&Prompt {
    system: "Write alt text for this caption, at most 120 characters.".into(),
    text: caption.clone(),
    quick: true,
})
.await;
match answer {
    Ok(answer) => println!("{} ({} tokens)", answer.text, answer.tokens),
    Err(Failure::NotSetUp | Failure::OverBudget) => {} // nothing to offer
    Err(error) => tracing::warn!(?error, "no suggestion"),
}
```

`quick: true` uses the model for short texts. Add `cms-module-ai = { path = "../ai" }` to the module's Cargo.toml and `"ai"` to `requires` in its manifest.

Anthropic is called through its Messages API with `anthropic-version: 2026-10-21`, at low effort, with server-side fallbacks for the models that support them; OpenAI and compatible services through `/v1/chat/completions`.

For a conversation in which the model calls tools, use `cms_module_ai::chat::converse` ([Assistant](assistant.md#for-developers)).

A module's own key or password setting can use the same storage as the API key: `Setting::secret` ([Modules](../modules.md)).

## Still to come

Alt text for media-library images, draft translations, an AI content check and a capability for plugins ([the plan](../plans/popular-modules.md#2-ai-a-writing-assistant-in-the-editor)).
