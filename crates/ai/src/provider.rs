//! The providers BoldPDF can connect to.

/// One AI provider.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ProviderId {
    Claude,
    ChatGpt,
    Gemini,
}

impl ProviderId {
    pub const ALL: [ProviderId; 3] = [ProviderId::Claude, ProviderId::ChatGpt, ProviderId::Gemini];

    /// The id settings and the keychain store it under.
    pub fn id(self) -> &'static str {
        match self {
            ProviderId::Claude => "claude",
            ProviderId::ChatGpt => "chatgpt",
            ProviderId::Gemini => "gemini",
        }
    }

    pub fn parse(id: &str) -> Option<ProviderId> {
        Self::ALL.into_iter().find(|p| p.id() == id)
    }

    /// The assistant's name and its maker, in English (product names aren't translated).
    pub fn label(self) -> &'static str {
        match self {
            ProviderId::Claude => "Claude (Anthropic)",
            ProviderId::ChatGpt => "ChatGPT (OpenAI)",
            ProviderId::Gemini => "Gemini (Google)",
        }
    }

    /// Where the user creates an API key.
    pub fn keys_url(self) -> &'static str {
        match self {
            ProviderId::Claude => "https://platform.claude.com/settings/keys",
            ProviderId::ChatGpt => "https://platform.openai.com/api-keys",
            ProviderId::Gemini => "https://aistudio.google.com/app/apikey",
        }
    }

    /// The models offered before the user's key has listed its own, the first being the default. Test connection
    /// replaces this list with the models the key can actually use.
    pub fn suggested_models(self) -> &'static [&'static str] {
        match self {
            ProviderId::Claude => &["claude-sonnet-5-5", "claude-opus-5-5", "claude-haiku-5-5"],
            ProviderId::ChatGpt => &["gpt-6.2-sol", "gpt-6.2-astra", "gpt-6-luna"],
            ProviderId::Gemini => &["gemini-flash-latest", "gemini-3.1-pro-preview"],
        }
    }

    pub fn default_model(self) -> &'static str {
        self.suggested_models().first().copied().unwrap_or_default()
    }
}
