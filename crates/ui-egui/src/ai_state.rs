//! BoldPDF's AI connection (Preferences ▸ AI): which provider and model to use, whether a key is saved, and the
//! connection test. Keys live in the system keychain through [`pdfcraft_ai::keys`]; this keeps only whether one is
//! there.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use pdfcraft_ai::{AiError, ProviderId};

/// What one connection test found: the models the key can use, or why it failed.
type TestResult = Result<Vec<String>, AiError>;

/// The AI settings and their session state.
pub struct AiState {
    /// The provider AI features use.
    pub provider: ProviderId,
    /// The model chosen for each provider.
    models: HashMap<ProviderId, String>,
    /// The models each provider's key listed in this session's last test.
    listed: HashMap<ProviderId, Vec<String>>,
    /// Whether the keychain holds a key, per provider: absent until looked up, `Err` when the keychain failed.
    #[cfg(not(target_arch = "wasm32"))]
    key_saved: HashMap<ProviderId, Result<bool, String>>,
    /// What the API key field holds; never saved anywhere but the keychain.
    pub key_input: String,
    /// The last thing to tell the user about a provider's key or test.
    status: HashMap<ProviderId, Result<String, String>>,
    /// A test running on a worker thread: its provider and the slot it answers in.
    test: Option<(ProviderId, Arc<Mutex<Option<TestResult>>>)>,
}

impl Default for AiState {
    fn default() -> Self {
        Self {
            provider: ProviderId::Claude,
            models: HashMap::new(),
            listed: HashMap::new(),
            #[cfg(not(target_arch = "wasm32"))]
            key_saved: HashMap::new(),
            key_input: String::new(),
            status: HashMap::new(),
            test: None,
        }
    }
}

impl AiState {
    /// The model chosen for `provider`, or its default.
    pub fn model(&self, provider: ProviderId) -> &str {
        self.models.get(&provider).map_or(provider.default_model(), String::as_str)
    }

    /// Chooses `model` for `provider`. A name no provider could have is refused.
    pub fn set_model(&mut self, provider: ProviderId, model: &str) {
        let ok = !model.is_empty() && model.len() <= 100 && model.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
        if ok {
            self.models.insert(provider, model.to_string());
        }
    }

    /// The models to offer for `provider`: the key's own list once tested, else the suggestions; the chosen model is
    /// always among them.
    pub fn model_options(&self, provider: ProviderId) -> Vec<String> {
        let mut options: Vec<String> = match self.listed.get(&provider) {
            Some(listed) if !listed.is_empty() => listed.clone(),
            _ => provider.suggested_models().iter().map(|m| (*m).to_string()).collect(),
        };
        let chosen = self.model(provider).to_string();
        if !options.contains(&chosen) {
            options.insert(0, chosen);
        }
        options
    }

    /// The last message about `provider`'s key or test.
    pub fn status(&self, provider: ProviderId) -> Option<&Result<String, String>> {
        self.status.get(&provider)
    }

    /// Whether a test for `provider` is running.
    pub fn testing(&self, provider: ProviderId) -> bool {
        self.test.as_ref().is_some_and(|(p, _)| *p == provider)
    }

    /// Takes a finished test's answer. Called every pass the AI page is shown.
    pub fn poll(&mut self) {
        let Some((provider, slot)) = &self.test else { return };
        let Some(result) = slot.lock().unwrap_or_else(PoisonError::into_inner).take() else { return };
        let provider = *provider;
        self.test = None;
        let message = match result {
            Ok(models) => {
                let chosen = self.model(provider).to_string();
                let line = if models.is_empty() || models.contains(&chosen) {
                    crate::i18n::fmt(tl!("Connected. {count} models are available to this key."), &[("count", &models.len().to_string())])
                } else {
                    crate::i18n::fmt(tl!("Connected, but this key can't use “{model}”. Choose one of its models."), &[("model", &chosen)])
                };
                self.listed.insert(provider, models);
                Ok(line)
            }
            Err(e) => Err(e.to_string()),
        };
        self.status.insert(provider, message);
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl AiState {
    /// Whether the keychain holds a key for `provider`, looked up once per session.
    pub fn key_saved(&mut self, provider: ProviderId) -> Result<bool, String> {
        self.key_saved.entry(provider).or_insert_with(|| pdfcraft_ai::keys::get(provider).map(|k| k.is_some()).map_err(|e| e.to_string())).clone()
    }

    /// Saves what the key field holds as `provider`'s key, then clears the field.
    pub fn save_key(&mut self, provider: ProviderId) {
        let key = pdfcraft_ai::Secret::new(std::mem::take(&mut self.key_input));
        let message = match pdfcraft_ai::keys::put(provider, &key) {
            Ok(()) => {
                self.key_saved.insert(provider, Ok(true));
                Ok(tl!("Key saved in the system keychain.").to_string())
            }
            Err(e) => Err(e.to_string()),
        };
        self.status.insert(provider, message);
    }

    /// Removes `provider`'s key from the keychain.
    pub fn remove_key(&mut self, provider: ProviderId) {
        let message = match pdfcraft_ai::keys::remove(provider) {
            Ok(()) => {
                self.key_saved.insert(provider, Ok(false));
                self.listed.remove(&provider);
                Ok(tl!("Key removed.").to_string())
            }
            Err(e) => Err(e.to_string()),
        };
        self.status.insert(provider, message);
    }

    /// Starts a connection test for `provider` on a worker thread: it checks the saved key and lists its models.
    /// No document text is sent. `ctx` repaints when the answer is in.
    pub fn start_test(&mut self, provider: ProviderId, ctx: &egui::Context) {
        if self.test.is_some() {
            return;
        }
        let key = match pdfcraft_ai::keys::get(provider) {
            Ok(Some(key)) => key,
            Ok(None) => {
                self.status.insert(provider, Err(AiError::NoKey.to_string()));
                return;
            }
            Err(e) => {
                self.status.insert(provider, Err(e.to_string()));
                return;
            }
        };
        let slot = Arc::new(Mutex::new(None));
        let answer = Arc::clone(&slot);
        let ctx = ctx.clone();
        let spawned = std::thread::Builder::new().name("boldpdf-ai-test".into()).spawn(move || {
            let result = pdfcraft_ai::list_models(&pdfcraft_ai::Https, provider, &key);
            *answer.lock().unwrap_or_else(PoisonError::into_inner) = Some(result);
            ctx.request_repaint();
        });
        match spawned {
            Ok(_) => self.test = Some((provider, slot)),
            Err(e) => {
                self.status.insert(provider, Err(e.to_string()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The model list follows what the key offers once tested, and keeps the chosen model in it.
    #[test]
    fn model_options_keep_the_chosen_model_and_follow_the_tested_list() {
        let mut ai = AiState::default();
        ai.set_model(ProviderId::ChatGpt, "gpt-custom-1");
        assert!(ai.model_options(ProviderId::ChatGpt).contains(&"gpt-custom-1".to_string()));
        ai.set_model(ProviderId::ChatGpt, "../etc");
        assert_eq!(ai.model(ProviderId::ChatGpt), "gpt-custom-1", "a name no provider could have is refused");

        let slot = Arc::new(Mutex::new(Some(Ok(vec!["gpt-a".to_string(), "gpt-b".to_string()]))));
        ai.test = Some((ProviderId::ChatGpt, slot));
        ai.poll();
        let options = ai.model_options(ProviderId::ChatGpt);
        assert!(options.contains(&"gpt-a".to_string()) && options.contains(&"gpt-custom-1".to_string()));
        assert!(matches!(ai.status(ProviderId::ChatGpt), Some(Ok(_))), "a finished test reports");
        assert!(!ai.testing(ProviderId::ChatGpt));
    }
}
