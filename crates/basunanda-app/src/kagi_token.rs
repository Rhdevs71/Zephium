//! The Kagi session token's home: the OS vault (macOS Keychain, Windows
//! Credential Manager), never the settings store. The store keeps only a
//! presence flag (`search.kagi-token` = "stored"); the token itself is read
//! once, cached in memory, and handed only to Kagi search URLs. It is never
//! logged, broadcast to the frame, or written anywhere else.

use std::sync::{Mutex, PoisonError};

/// The vault item, shared by every profile like the account bearer.
#[cfg(all(any(target_os = "macos", target_os = "windows"), not(test)))]
const ITEM: &str = "app.basunanda.search.kagi";

/// `None` until first read; then the token, or its absence.
static CACHED: Mutex<Option<Option<String>>> = Mutex::new(None);

fn cached() -> Option<Option<String>> {
    CACHED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

fn remember(token: Option<String>) {
    *CACHED.lock().unwrap_or_else(PoisonError::into_inner) = Some(token);
}

/// The saved token, if any. A vault that cannot be read reads as no token:
/// Kagi then relies on its session cookie instead of failing the search.
pub fn load() -> Option<String> {
    if let Some(token) = cached() {
        return token;
    }
    let token = platform::read();
    remember(token.clone());
    token
}

/// Saves `token` to the vault. False means nothing was stored anywhere —
/// there is no plain-text fallback.
pub fn store(token: &str) -> bool {
    if platform::write(token) {
        remember(Some(token.to_owned()));
        true
    } else {
        false
    }
}

/// Removes the saved token. Clearing an absent token succeeds.
pub fn clear() -> bool {
    if platform::delete() {
        remember(None);
        true
    } else {
        false
    }
}

#[cfg(all(any(target_os = "macos", target_os = "windows"), not(test)))]
mod platform {
    use super::ITEM;

    pub fn read() -> Option<String> {
        let _turn = basunanda_credentials::turn().ok()?;
        let bytes = basunanda_credentials::read(ITEM).ok()?;
        let token = String::from_utf8(bytes.to_vec()).ok()?;
        basunanda_core::search::normalize_kagi_token(&token)
    }

    pub fn write(token: &str) -> bool {
        let Ok(_turn) = basunanda_credentials::turn() else {
            return false;
        };
        basunanda_credentials::write(ITEM, token.as_bytes()).is_ok()
    }

    pub fn delete() -> bool {
        let Ok(_turn) = basunanda_credentials::turn() else {
            return false;
        };
        matches!(
            basunanda_credentials::delete(ITEM),
            Ok(()) | Err(basunanda_credentials::VaultError::Missing)
        )
    }
}

/// Tests get an in-memory vault, never the OS one.
#[cfg(test)]
mod platform {
    use std::sync::{Mutex, PoisonError};

    static MEMORY: Mutex<Option<String>> = Mutex::new(None);

    pub fn read() -> Option<String> {
        MEMORY
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn write(token: &str) -> bool {
        *MEMORY.lock().unwrap_or_else(PoisonError::into_inner) = Some(token.to_owned());
        true
    }

    pub fn delete() -> bool {
        *MEMORY.lock().unwrap_or_else(PoisonError::into_inner) = None;
        true
    }
}

/// Linux is not a supported platform and has no vault here; refuse rather
/// than store a credential in plain text.
#[cfg(not(any(target_os = "macos", target_os = "windows", test)))]
mod platform {
    pub fn read() -> Option<String> {
        None
    }

    pub fn write(_token: &str) -> bool {
        false
    }

    pub fn delete() -> bool {
        true
    }
}
