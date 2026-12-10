//! An API key held in memory.

use zeroize::Zeroize;

/// An API key. It never prints, and its bytes are overwritten when it is dropped.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    /// `key` without the spaces and line breaks a paste brings along.
    pub fn new(key: impl Into<String>) -> Self {
        let mut key = key.into();
        let trimmed = key.trim().to_string();
        key.zeroize();
        Self(trimmed)
    }

    /// The key, for the request header that needs it.
    pub fn expose(&self) -> &str {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(…)")
    }
}
