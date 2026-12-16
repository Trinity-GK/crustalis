//! The provider staff chose under Admin → Settings → AI, and [`complete`], which asks it one thing
//! under the site's monthly budget. Anthropic is called through its Messages API; OpenAI and
//! compatible services (Ollama, a local server) through `/v1/chat/completions`.

use laravel::http::client;
use laravel::prelude::*;
use serde_json::{Value, json};

use cms_kernel::modules::settings;

use crate::usage;

pub(crate) const ANTHROPIC: &str = "https://api.anthropic.com/v1/messages";
pub(crate) const ANTHROPIC_VERSION: &str = "2026-10-21";
const OPENAI: &str = "https://api.openai.com";
const WRITING: &str = "claude-sonnet-5-5";
const QUICK: &str = "claude-haiku-5-5";

/// Claude models that take `output_config.effort`; others (older or unknown) get the default.
pub(crate) const WITH_EFFORT: &[&str] = &[
    "claude-fable-5",
    "claude-opus-5",
    "claude-sonnet-5",
    "claude-haiku-5",
    "claude-opus-4-8",
    "claude-opus-4-7",
    "claude-opus-4-6",
    "claude-sonnet-4-6",
];

/// Models the API retries on another model when it declines a request (server-side fallbacks).
pub(crate) const WITH_FALLBACKS: &[&str] = &[
    "claude-fable-5-2",
    "claude-fable-5-1",
    "claude-opus-5-5",
    "claude-opus-5",
    "claude-sonnet-5-5",
];

/// One request: instructions, the text they apply to, and whether it's a short task (a
/// headline, say) for the quicker model.
#[derive(Debug, Clone)]
pub struct Prompt {
    pub system: String,
    pub text: String,
    pub quick: bool,
}

#[derive(Debug, Clone)]
pub struct Answer {
    pub text: String,
    /// What was sent and received, as the provider counted it.
    pub tokens: i64,
}

/// Why there's no answer.
#[derive(Debug)]
pub enum Failure {
    /// No provider is set up.
    NotSetUp,
    /// The month's `monthly_tokens` are used up.
    OverBudget,
    /// The model declined.
    Refused,
    /// The provider failed or couldn't be reached; the detail is for the log.
    Unavailable(String),
    Other(laravel::Error),
}

impl From<laravel::Error> for Failure {
    fn from(error: laravel::Error) -> Self {
        Failure::Other(error)
    }
}

impl From<client::Error> for Failure {
    fn from(error: client::Error) -> Self {
        Failure::Unavailable(error.to_string())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Anthropic,
    OpenAi,
    Compatible,
}

#[derive(Debug, Clone)]
pub struct Provider {
    pub(crate) kind: Kind,
    pub(crate) key: Option<String>,
    pub(crate) base_url: String,
    writing_model: String,
    quick_model: String,
}

impl Provider {
    /// The provider from the settings, or `None` while it lacks a key, an address or a model.
    pub async fn current() -> laravel::Result<Option<Provider>> {
        let values = settings::of("ai".to_owned()).await?;
        let kind = match values.text("provider") {
            "openai" => Kind::OpenAi,
            "compatible" => Kind::Compatible,
            _ => Kind::Anthropic,
        };
        let provider = Provider {
            kind,
            key: values.secret("api_key"),
            base_url: values.text("base_url").trim_end_matches('/').to_owned(),
            writing_model: values.text("writing_model").to_owned(),
            quick_model: values.text("quick_model").to_owned(),
        };
        let ready = match kind {
            Kind::Anthropic => provider.key.is_some(),
            Kind::OpenAi => provider.key.is_some() && !provider.writing_model.is_empty(),
            Kind::Compatible => !provider.base_url.is_empty() && !provider.writing_model.is_empty(),
        };

        Ok(ready.then_some(provider))
    }

    pub(crate) fn model(&self, quick: bool) -> &str {
        let writing = match (self.kind, self.writing_model.as_str()) {
            (Kind::Anthropic, "") => WRITING,
            (_, model) => model,
        };
        match (quick, self.kind, self.quick_model.as_str()) {
            (false, _, _) => writing,
            (true, Kind::Anthropic, "") => QUICK,
            (true, _, "") => writing,
            (true, _, model) => model,
        }
    }

    /// Where OpenAI and compatible services take `/v1/chat/completions`.
    pub(crate) fn openai_base(&self) -> &str {
        match self.kind {
            Kind::OpenAi if self.base_url.is_empty() => OPENAI,
            _ => self.base_url.trim_end_matches("/v1"),
        }
    }

    async fn ask(&self, prompt: &Prompt) -> Result<Answer, Failure> {
        match self.kind {
            Kind::Anthropic => self.ask_anthropic(prompt).await,
            Kind::OpenAi | Kind::Compatible => self.ask_openai(prompt).await,
        }
    }

    async fn ask_anthropic(&self, prompt: &Prompt) -> Result<Answer, Failure> {
        let model = self.model(prompt.quick);
        let mut body = json!({
            "model": model,
            "max_tokens": 16000,
            "system": prompt.system,
            "messages": [{ "role": "user", "content": prompt.text }],
        });
        // Rewriting a page needs little deliberation, and low effort answers sooner.
        if WITH_EFFORT.iter().any(|prefix| model.starts_with(prefix)) {
            body["output_config"] = json!({ "effort": "low" });
        }
        let mut request = client::post(ANTHROPIC)
            .header("x-api-key", self.key.as_deref().unwrap_or_default())
            .header("anthropic-version", ANTHROPIC_VERSION)
            .timeout(90.seconds());
        if WITH_FALLBACKS.contains(&model) {
            body["fallbacks"] = json!("default");
            request = request.header("anthropic-beta", "server-side-fallback-2026-07-01");
        }

        let response = request.json(body).await?;
        let reply: Value = response.json().unwrap_or(Value::Null);
        if !response.successful() {
            return Err(Failure::Unavailable(format!(
                "Anthropic answered {}: {}",
                response.status(),
                reply["error"]["message"]
                    .as_str()
                    .map_or_else(|| response.text().into_owned(), str::to_owned)
            )));
        }
        if reply["stop_reason"] == "refusal" {
            return Err(Failure::Refused);
        }
        // Thinking blocks come first; the answer is the text blocks.
        let text: String = reply["content"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|block| block["type"] == "text")
            .filter_map(|block| block["text"].as_str())
            .collect();
        let tokens = reply["usage"]["input_tokens"].as_i64().unwrap_or_default()
            + reply["usage"]["output_tokens"].as_i64().unwrap_or_default();

        Ok(Answer { text, tokens })
    }

    async fn ask_openai(&self, prompt: &Prompt) -> Result<Answer, Failure> {
        let base = self.openai_base();
        let mut request = client::post(format!("{base}/v1/chat/completions")).timeout(90.seconds());
        if let Some(key) = &self.key {
            request = request.header("authorization", format!("Bearer {key}"));
        }

        let response = request
            .json(json!({
                "model": self.model(prompt.quick),
                "messages": [
                    { "role": "system", "content": prompt.system },
                    { "role": "user", "content": prompt.text },
                ],
            }))
            .await?;
        let reply: Value = response.json().unwrap_or(Value::Null);
        if !response.successful() {
            return Err(Failure::Unavailable(format!(
                "{base} answered {}: {}",
                response.status(),
                reply["error"]["message"]
                    .as_str()
                    .map_or_else(|| response.text().into_owned(), str::to_owned)
            )));
        }
        let choice = &reply["choices"][0];
        if choice["finish_reason"] == "content_filter" || choice["message"]["refusal"].is_string() {
            return Err(Failure::Refused);
        }

        Ok(Answer {
            text: choice["message"]["content"].as_str().unwrap_or_default().to_owned(),
            tokens: reply["usage"]["total_tokens"].as_i64().unwrap_or_default(),
        })
    }
}

/// Asks the chosen provider, if the month's budget allows, and counts what it used. For modules
/// and plugins that want the same provider and budget as the editor's assistant.
pub async fn complete(prompt: &Prompt) -> Result<Answer, Failure> {
    let Some(provider) = Provider::current().await? else {
        return Err(Failure::NotSetUp);
    };
    if usage::spent().await? {
        return Err(Failure::OverBudget);
    }

    let answer = provider.ask(prompt).await?;
    usage::record(answer.tokens).await?;

    Ok(Answer {
        text: answer.text.trim().to_owned(),
        ..answer
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn provider(kind: Kind, writing: &str, quick: &str) -> Provider {
        Provider {
            kind,
            key: None,
            base_url: String::new(),
            writing_model: writing.to_owned(),
            quick_model: quick.to_owned(),
        }
    }

    #[test]
    fn models_default_to_claude_only_with_anthropic() {
        let anthropic = provider(Kind::Anthropic, "", "");
        assert_eq!((anthropic.model(false), anthropic.model(true)), (WRITING, QUICK));

        let chosen = provider(Kind::Anthropic, "claude-opus-5-5", "");
        assert_eq!((chosen.model(false), chosen.model(true)), ("claude-opus-5-5", QUICK));

        let local = provider(Kind::Compatible, "llama3.1", "");
        assert_eq!((local.model(false), local.model(true)), ("llama3.1", "llama3.1"));
    }
}
