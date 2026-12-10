//! What can go wrong talking to a provider, worded for the person reading it.

/// A failed request.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AiError {
    /// No API key is saved for the provider.
    #[error("No API key is saved for this provider.")]
    NoKey,
    /// The provider refused the key (HTTP 401 or 403).
    #[error("The provider rejected the API key. Check that it was copied whole and is still active.")]
    KeyRejected,
    /// The model isn't one the key can use (HTTP 404).
    #[error("The provider doesn't offer model “{0}” to this key.")]
    UnknownModel(String),
    /// Too many requests or no credit left (HTTP 429).
    #[error("The provider is limiting requests or the account is out of credit. Try again later or check the account's billing.")]
    RateLimited,
    /// Any other answer the provider gave, with its own message when it sent one.
    #[error("The provider answered with an error (HTTP {status}): {message}")]
    Provider { status: u16, message: String },
    /// The reply stopped at the length limit, so it is incomplete.
    #[error("The reply was cut off at the length limit.")]
    Truncated,
    /// The provider couldn't be reached.
    #[error("Couldn't reach the provider: {0}")]
    Network(String),
    /// The provider's answer wasn't in the expected shape.
    #[error("The provider's answer couldn't be read: {0}")]
    BadResponse(String),
    /// The operating system's keychain refused or isn't available.
    #[error("The system keychain couldn't be used: {0}")]
    Keychain(String),
}
