//! Requests to each provider's own API, and reading their answers.
//!
//! - Claude: the Messages API (`POST /v1/messages`, `x-api-key`). Anthropic's OpenAI-compatible layer is meant for
//!   trying models out, not for production use, so it isn't used.
//! - ChatGPT: Chat Completions (`POST /v1/chat/completions`, `Authorization: Bearer`). Only
//!   `max_completion_tokens` is sent: current models refuse `max_tokens` and a non-default temperature.
//! - Gemini: `generateContent` (`x-goog-api-key`). No sampling parameters: current models refuse them.

use serde_json::{Value, json};

use crate::{AiError, ProviderId, Secret};

const CLAUDE_BASE: &str = "https://api.anthropic.com/v1";
const CLAUDE_VERSION: &str = "2023-06-01";
const OPENAI_BASE: &str = "https://api.openai.com/v1";
const GEMINI_BASE: &str = "https://generativelanguage.googleapis.com/v1beta";

/// The longest model name accepted. A model goes into Gemini's URL path, so its characters are checked too.
const MAX_MODEL_CHARS: usize = 100;

/// Who said a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Speaker {
    User,
    Assistant,
}

/// One turn of a conversation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    pub speaker: Speaker,
    pub text: String,
}

impl Message {
    pub fn user(text: impl Into<String>) -> Self {
        Self { speaker: Speaker::User, text: text.into() }
    }

    pub fn assistant(text: impl Into<String>) -> Self {
        Self { speaker: Speaker::Assistant, text: text.into() }
    }
}

/// What one request sends: instructions, the turns so far (ending with the user's), and the reply's length limit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conversation {
    pub system: String,
    pub messages: Vec<Message>,
    pub max_tokens: u32,
}

/// Sends one HTTP request. `body` is `None` for a GET. The answer is the status and the body read as JSON
/// (`Value::Null` when it isn't JSON); a status other than 2xx is an answer, not an error.
pub trait Transport {
    fn send(&self, url: &str, headers: &[(&str, &str)], body: Option<&Value>) -> Result<(u16, Value), AiError>;
}

/// The real network.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Copy, Debug, Default)]
pub struct Https;

#[cfg(not(target_arch = "wasm32"))]
impl Transport for Https {
    fn send(&self, url: &str, headers: &[(&str, &str)], body: Option<&Value>) -> Result<(u16, Value), AiError> {
        use std::time::Duration;
        // Finite deadlines: an endpoint that accepts the socket and never answers mustn't hang the job. The reply
        // budget is long because a model sends nothing until it has finished writing.
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_connect(Some(Duration::from_secs(15)))
            .timeout_send_request(Some(Duration::from_secs(30)))
            .timeout_send_body(Some(Duration::from_secs(120)))
            .timeout_recv_response(Some(Duration::from_secs(300)))
            .timeout_recv_body(Some(Duration::from_secs(300)))
            .build()
            .into();
        let network = |e: ureq::Error| AiError::Network(e.to_string());
        let mut response = match body {
            Some(body) => {
                let mut req = agent.post(url);
                for (name, value) in headers {
                    req = req.header(*name, *value);
                }
                req.send_json(body).map_err(network)?
            }
            None => {
                let mut req = agent.get(url);
                for (name, value) in headers {
                    req = req.header(*name, *value);
                }
                req.call().map_err(network)?
            }
        };
        let status = response.status().as_u16();
        let text = response.body_mut().with_config().limit(32 * 1024 * 1024).read_to_string().map_err(network)?;
        Ok((status, serde_json::from_str(&text).unwrap_or(Value::Null)))
    }
}

/// Sends `conversation` to `model` and returns the reply's text.
pub fn complete(transport: &dyn Transport, provider: ProviderId, key: &Secret, model: &str, conversation: &Conversation) -> Result<String, AiError> {
    if key.is_empty() {
        return Err(AiError::NoKey);
    }
    check_model(model)?;
    let (url, auth, body) = match provider {
        ProviderId::Claude => (format!("{CLAUDE_BASE}/messages"), claude_auth(key), claude_body(model, conversation)),
        ProviderId::ChatGpt => (format!("{OPENAI_BASE}/chat/completions"), bearer(key), openai_body(model, conversation)),
        ProviderId::Gemini => (format!("{GEMINI_BASE}/models/{model}:generateContent"), gemini_auth(key), gemini_body(conversation)),
    };
    let headers: Vec<(&str, &str)> = auth.iter().map(|(n, v)| (*n, v.as_str())).collect();
    let (status, answer) = transport.send(&url, &headers, Some(&body))?;
    if !(200..300).contains(&status) {
        return Err(error_of(provider, status, &answer, model));
    }
    match provider {
        ProviderId::Claude => claude_reply(&answer),
        ProviderId::ChatGpt => openai_reply(&answer),
        ProviderId::Gemini => gemini_reply(&answer),
    }
}

/// Checks `key` and lists the text models it can use, sorted. No document text is sent.
pub fn list_models(transport: &dyn Transport, provider: ProviderId, key: &Secret) -> Result<Vec<String>, AiError> {
    if key.is_empty() {
        return Err(AiError::NoKey);
    }
    let (url, auth) = match provider {
        ProviderId::Claude => (format!("{CLAUDE_BASE}/models?limit=1000"), claude_auth(key)),
        ProviderId::ChatGpt => (format!("{OPENAI_BASE}/models"), bearer(key)),
        ProviderId::Gemini => (format!("{GEMINI_BASE}/models?pageSize=1000"), gemini_auth(key)),
    };
    let headers: Vec<(&str, &str)> = auth.iter().map(|(n, v)| (*n, v.as_str())).collect();
    let (status, answer) = transport.send(&url, &headers, None)?;
    if !(200..300).contains(&status) {
        return Err(error_of(provider, status, &answer, ""));
    }
    let mut models: Vec<String> = match provider {
        ProviderId::Claude => ids(&answer, "/data", "id").collect(),
        ProviderId::ChatGpt => ids(&answer, "/data", "id").filter(|id| is_openai_text_model(id)).collect(),
        ProviderId::Gemini => answer
            .get("models")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|m| m.get("supportedGenerationMethods").and_then(Value::as_array).is_some_and(|ms| ms.iter().any(|x| x == "generateContent")))
            .filter_map(|m| m.get("name").and_then(Value::as_str))
            .map(|name| name.strip_prefix("models/").unwrap_or(name).to_string())
            .collect(),
    };
    models.sort();
    models.dedup();
    Ok(models)
}

fn ids<'a>(answer: &'a Value, list: &str, field: &'a str) -> impl Iterator<Item = String> + 'a {
    answer.pointer(list).and_then(Value::as_array).into_iter().flatten().filter_map(move |m| m.get(field).and_then(Value::as_str)).map(str::to_string)
}

/// Whether an OpenAI model id is a chat model, not an image, audio, embedding or moderation one.
fn is_openai_text_model(id: &str) -> bool {
    const NOT_TEXT: [&str; 9] = ["audio", "realtime", "tts", "transcribe", "image", "embedding", "moderation", "search", "whisper"];
    (id.starts_with("gpt-") || id.starts_with("chatgpt-") || id.starts_with('o')) && !NOT_TEXT.iter().any(|n| id.contains(n))
}

fn check_model(model: &str) -> Result<(), AiError> {
    let ok = !model.is_empty() && model.len() <= MAX_MODEL_CHARS && model.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    if ok { Ok(()) } else { Err(AiError::UnknownModel(model.chars().take(MAX_MODEL_CHARS).collect())) }
}

fn claude_auth(key: &Secret) -> Vec<(&'static str, String)> {
    vec![("x-api-key", key.expose().to_string()), ("anthropic-version", CLAUDE_VERSION.to_string())]
}

fn bearer(key: &Secret) -> Vec<(&'static str, String)> {
    vec![("Authorization", format!("Bearer {}", key.expose()))]
}

fn gemini_auth(key: &Secret) -> Vec<(&'static str, String)> {
    vec![("x-goog-api-key", key.expose().to_string())]
}

fn role(speaker: Speaker, assistant: &'static str) -> &'static str {
    match speaker {
        Speaker::User => "user",
        Speaker::Assistant => assistant,
    }
}

fn claude_body(model: &str, c: &Conversation) -> Value {
    let messages: Vec<Value> = c.messages.iter().map(|m| json!({"role": role(m.speaker, "assistant"), "content": m.text})).collect();
    let mut body = json!({"model": model, "max_tokens": c.max_tokens, "messages": messages});
    if !c.system.is_empty() {
        body["system"] = json!(c.system);
    }
    body
}

fn openai_body(model: &str, c: &Conversation) -> Value {
    let mut messages = Vec::with_capacity(c.messages.len() + 1);
    if !c.system.is_empty() {
        messages.push(json!({"role": "system", "content": c.system}));
    }
    messages.extend(c.messages.iter().map(|m| json!({"role": role(m.speaker, "assistant"), "content": m.text})));
    json!({"model": model, "max_completion_tokens": c.max_tokens, "messages": messages})
}

fn gemini_body(c: &Conversation) -> Value {
    let contents: Vec<Value> = c.messages.iter().map(|m| json!({"role": role(m.speaker, "model"), "parts": [{"text": m.text}]})).collect();
    let mut body = json!({"contents": contents, "generationConfig": {"maxOutputTokens": c.max_tokens}});
    if !c.system.is_empty() {
        body["systemInstruction"] = json!({"parts": [{"text": c.system}]});
    }
    body
}

fn claude_reply(answer: &Value) -> Result<String, AiError> {
    if answer.get("stop_reason").and_then(Value::as_str) == Some("max_tokens") {
        return Err(AiError::Truncated);
    }
    let blocks = answer.get("content").and_then(Value::as_array).ok_or_else(|| AiError::BadResponse("no content".into()))?;
    let text: String = blocks
        .iter()
        .filter(|b| b.get("type").and_then(Value::as_str) == Some("text"))
        .filter_map(|b| b.get("text").and_then(Value::as_str))
        .collect();
    if text.is_empty() { Err(AiError::BadResponse("the reply had no text".into())) } else { Ok(text) }
}

fn openai_reply(answer: &Value) -> Result<String, AiError> {
    if answer.pointer("/choices/0/finish_reason").and_then(Value::as_str) == Some("length") {
        return Err(AiError::Truncated);
    }
    answer
        .pointer("/choices/0/message/content")
        .and_then(Value::as_str)
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .ok_or_else(|| AiError::BadResponse("the reply had no text".into()))
}

fn gemini_reply(answer: &Value) -> Result<String, AiError> {
    let Some(candidate) = answer.pointer("/candidates/0") else {
        let why = answer.pointer("/promptFeedback/blockReason").and_then(Value::as_str).unwrap_or("no reply");
        return Err(AiError::BadResponse(format!("Gemini returned no answer ({why})")));
    };
    if candidate.get("finishReason").and_then(Value::as_str) == Some("MAX_TOKENS") {
        return Err(AiError::Truncated);
    }
    let text: String = candidate
        .pointer("/content/parts")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        // A part marked `thought` is the model's reasoning, not its answer.
        .filter(|p| p.get("thought").and_then(Value::as_bool) != Some(true))
        .filter_map(|p| p.get("text").and_then(Value::as_str))
        .collect();
    if text.is_empty() { Err(AiError::BadResponse("the reply had no text".into())) } else { Ok(text) }
}

/// The error a non-2xx answer means.
fn error_of(provider: ProviderId, status: u16, answer: &Value, model: &str) -> AiError {
    let message = answer.pointer("/error/message").and_then(Value::as_str).unwrap_or("").chars().take(500).collect::<String>();
    // Gemini answers a bad key with 400 and reason API_KEY_INVALID.
    let gemini_bad_key =
        provider == ProviderId::Gemini && status == 400 && (message.contains("API key") || answer.to_string().contains("API_KEY_INVALID"));
    match status {
        401 | 403 => AiError::KeyRejected,
        _ if gemini_bad_key => AiError::KeyRejected,
        404 if !model.is_empty() => AiError::UnknownModel(model.to_string()),
        429 => AiError::RateLimited,
        _ => AiError::Provider { status, message: if message.is_empty() { "no details".into() } else { message } },
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    /// One request as sent: the URL, the headers and the body.
    type Sent = (String, Vec<(String, String)>, Option<Value>);

    /// Answers every request with one canned response and remembers what was sent.
    struct Canned {
        status: u16,
        answer: Value,
        sent: RefCell<Vec<Sent>>,
    }

    impl Canned {
        fn new(status: u16, answer: Value) -> Self {
            Self { status, answer, sent: RefCell::new(Vec::new()) }
        }

        fn last(&self) -> Sent {
            self.sent.borrow().last().cloned().unwrap_or_default()
        }
    }

    impl Transport for Canned {
        fn send(&self, url: &str, headers: &[(&str, &str)], body: Option<&Value>) -> Result<(u16, Value), AiError> {
            let headers = headers.iter().map(|(n, v)| ((*n).to_string(), (*v).to_string())).collect();
            self.sent.borrow_mut().push((url.to_string(), headers, body.cloned()));
            Ok((self.status, self.answer.clone()))
        }
    }

    fn conversation() -> Conversation {
        Conversation {
            system: "You read PDFs.".into(),
            messages: vec![Message::user("What is this?"), Message::assistant("A submittal."), Message::user("For which job?")],
            max_tokens: 2000,
        }
    }

    fn header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
        headers.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }

    /// Each provider gets its own key header and its own way of carrying the instructions and the turns, and the
    /// reply's text comes back from each answer shape.
    #[test]
    fn each_provider_sends_its_own_request_shape_and_reads_its_reply() {
        let key = Secret::new("  sk-test \n");

        let claude = Canned::new(200, json!({"content": [{"type": "text", "text": "Job 101"}], "stop_reason": "end_turn"}));
        assert_eq!(complete(&claude, ProviderId::Claude, &key, "claude-sonnet-5-5", &conversation()).as_deref(), Ok("Job 101"));
        let (url, headers, body) = claude.last();
        assert!(url.ends_with("/v1/messages"));
        assert_eq!(header(&headers, "x-api-key"), Some("sk-test"), "the pasted key is trimmed");
        assert!(header(&headers, "anthropic-version").is_some());
        let body = body.unwrap_or_default();
        assert_eq!(body["system"], "You read PDFs.");
        assert_eq!(body["messages"].as_array().map(Vec::len), Some(3), "the instructions aren't a turn");

        let openai = Canned::new(200, json!({"choices": [{"message": {"content": "Job 101"}, "finish_reason": "stop"}]}));
        assert_eq!(complete(&openai, ProviderId::ChatGpt, &key, "gpt-6.2-sol", &conversation()).as_deref(), Ok("Job 101"));
        let (_, headers, body) = openai.last();
        assert_eq!(header(&headers, "Authorization"), Some("Bearer sk-test"));
        let body = body.unwrap_or_default();
        assert!(body.get("max_tokens").is_none() && body.get("temperature").is_none(), "current models refuse both");
        assert_eq!(body["messages"][0]["role"], "system");

        let gemini = Canned::new(200, json!({"candidates": [{"content": {"parts": [{"text": "thinking…", "thought": true}, {"text": "Job 101"}]}}]}));
        assert_eq!(complete(&gemini, ProviderId::Gemini, &key, "gemini-flash-latest", &conversation()).as_deref(), Ok("Job 101"));
        let (url, headers, body) = gemini.last();
        assert!(url.contains("/models/gemini-flash-latest:generateContent"));
        assert!(!url.contains("sk-test"), "the key goes in a header, not the URL");
        assert_eq!(header(&headers, "x-goog-api-key"), Some("sk-test"));
        let body = body.unwrap_or_default();
        assert_eq!(body["contents"][1]["role"], "model");
        assert!(body["systemInstruction"].is_object());
    }

    /// A rejected key, an unknown model and a cut-off reply each say so, rather than passing for a reply.
    #[test]
    fn failures_are_reported_as_what_went_wrong() {
        let key = Secret::new("sk-test");
        let rejected = Canned::new(401, json!({"error": {"message": "invalid x-api-key"}}));
        assert_eq!(complete(&rejected, ProviderId::Claude, &key, "claude-sonnet-5-5", &conversation()), Err(AiError::KeyRejected));
        let gemini_bad_key =
            Canned::new(400, json!({"error": {"message": "API key not valid. Please pass a valid API key.", "status": "INVALID_ARGUMENT"}}));
        assert_eq!(list_models(&gemini_bad_key, ProviderId::Gemini, &key), Err(AiError::KeyRejected));
        let unknown = Canned::new(404, json!({"error": {"message": "model not found"}}));
        assert!(matches!(complete(&unknown, ProviderId::ChatGpt, &key, "gpt-x", &conversation()), Err(AiError::UnknownModel(_))));
        let cut = Canned::new(200, json!({"content": [{"type": "text", "text": "Half an ans"}], "stop_reason": "max_tokens"}));
        assert_eq!(complete(&cut, ProviderId::Claude, &key, "claude-sonnet-5-5", &conversation()), Err(AiError::Truncated));
        let none = Canned::new(200, json!({}));
        assert_eq!(
            complete(&none, ProviderId::Claude, &Secret::new(" "), "m", &conversation()),
            Err(AiError::NoKey),
            "nothing is sent without a key"
        );
        assert!(none.sent.borrow().is_empty());
        assert!(
            matches!(complete(&none, ProviderId::Gemini, &key, "../files", &conversation()), Err(AiError::UnknownModel(_))),
            "a model can't change the URL path"
        );
    }

    /// The model list keeps only models that write text.
    #[test]
    fn listed_models_are_text_models_only() {
        let key = Secret::new("sk-test");
        let openai = Canned::new(
            200,
            json!({"data": [{"id": "gpt-6.2-sol"}, {"id": "gpt-image-2"}, {"id": "text-embedding-3-large"}, {"id": "gpt-realtime-2"}]}),
        );
        assert_eq!(list_models(&openai, ProviderId::ChatGpt, &key), Ok(vec!["gpt-6.2-sol".to_string()]));
        let gemini = Canned::new(
            200,
            json!({"models": [
                {"name": "models/gemini-flash-latest", "supportedGenerationMethods": ["generateContent", "countTokens"]},
                {"name": "models/text-embedding-004", "supportedGenerationMethods": ["embedContent"]}
            ]}),
        );
        assert_eq!(list_models(&gemini, ProviderId::Gemini, &key), Ok(vec!["gemini-flash-latest".to_string()]));
    }
}
