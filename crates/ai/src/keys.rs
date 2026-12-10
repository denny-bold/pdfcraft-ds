//! API keys in the operating system's keychain: Windows Credential Manager, the macOS Keychain, or the Secret
//! Service on Linux. Each provider has one entry, under the service [`SERVICE`] and the provider's id. A key is never
//! written to a settings file; a machine with no keychain can't keep one.

use crate::{AiError, ProviderId, Secret};

/// The keychain service every BoldPDF key is filed under; Credential Manager lists it as `<provider>.boldpdf.ai`.
pub const SERVICE: &str = "boldpdf.ai";

fn entry(provider: ProviderId) -> Result<keyring_core::Entry, AiError> {
    // Installs the platform store on the first call, once per process.
    if let Err(e) = keyring::Entry::store_status() {
        return Err(AiError::Keychain(e.to_string()));
    }
    #[cfg(target_os = "windows")]
    {
        // Local, not the store's default Enterprise: an Enterprise credential roams with the profile, and a key
        // saved on this machine stays on it.
        let modifiers = std::collections::HashMap::from([("persistence", "Local")]);
        keyring_core::Entry::new_with_modifiers(SERVICE, provider.id(), &modifiers).map_err(|e| AiError::Keychain(e.to_string()))
    }
    #[cfg(not(target_os = "windows"))]
    keyring_core::Entry::new(SERVICE, provider.id()).map_err(|e| AiError::Keychain(e.to_string()))
}

/// The saved key for `provider`, or `None` when none is saved.
pub fn get(provider: ProviderId) -> Result<Option<Secret>, AiError> {
    match entry(provider)?.get_password() {
        Ok(key) => Ok(Some(Secret::new(key))),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(AiError::Keychain(e.to_string())),
    }
}

/// Saves `key` for `provider`, replacing any earlier one.
pub fn put(provider: ProviderId, key: &Secret) -> Result<(), AiError> {
    if key.is_empty() {
        return Err(AiError::NoKey);
    }
    entry(provider)?.set_password(key.expose()).map_err(|e| AiError::Keychain(e.to_string()))
}

/// Removes the saved key for `provider`. Already gone is success.
pub fn remove(provider: ProviderId) -> Result<(), AiError> {
    match entry(provider)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(AiError::Keychain(e.to_string())),
    }
}
