//! Connections to AI assistants for BoldPDF: Claude (Anthropic), ChatGPT (OpenAI) and Gemini (Google), each through
//! its own HTTP API with the user's own API key. The key lives in the operating system's keychain ([`keys`]), never
//! in a settings file.
//!
//! [`complete`] sends one conversation and returns the reply's text; [`list_models`] checks a key and lists the
//! models it can use. Both go through a [`Transport`], so the request and response shapes are tested without a
//! network.

mod client;
mod error;
#[cfg(not(target_arch = "wasm32"))]
pub mod keys;
mod provider;
mod secret;

#[cfg(not(target_arch = "wasm32"))]
pub use client::Https;
pub use client::{Conversation, Message, Speaker, Transport, complete, list_models};
pub use error::AiError;
pub use provider::ProviderId;
pub use secret::Secret;
