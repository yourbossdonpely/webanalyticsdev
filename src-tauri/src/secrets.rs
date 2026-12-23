//! Web Analytics Dev by Don PELY — OS-keyring secret vault.
//!
//! Cloudflare API tokens (and the migrated remote-collector token) live in
//! the OS credential store — never in plaintext JSON, logs, or the webview.
//! Metadata (labels, last-4 hints) lives in JSON; see `store_cf.rs`.

// TODO(Task 2): remove once account commands consume this module.
#![allow(dead_code)]

use secrecy::{ExposeSecret, SecretString};
#[cfg(test)]
use std::collections::HashMap;
#[cfg(test)]
use std::sync::Mutex;

pub const SERVICE: &str = "com.donpely.web-analytics-dev";
const REMOTE_ENTRY: &str = "remote-collector";

fn cf_entry(uid: &str) -> String {
    format!("cloudflare:{uid}")
}

/// Maps any secret-store failure to an actionable message. Takes `Display`
/// so tests don't couple to any backend's error enum shapes.
pub fn map_secret_error(detail: impl std::fmt::Display) -> String {
    format!(
        "OS keyring unavailable ({detail}) — enable your system keyring (on Linux: gnome-keyring or KWallet with a running Secret Service). Tokens are never stored in plaintext."
    )
}

pub trait SecretStore {
    fn set(&self, service: &str, account: &str, secret: &str) -> Result<(), String>;
    fn get(&self, service: &str, account: &str) -> Result<Option<String>, String>;
    fn delete(&self, service: &str, account: &str) -> Result<(), String>;
}

/// Production backend: Windows Credential Manager, macOS Keychain, Linux Secret Service.
pub struct KeyringStore;

impl SecretStore for KeyringStore {
    fn set(&self, service: &str, account: &str, secret: &str) -> Result<(), String> {
        let entry = keyring::Entry::new(service, account).map_err(map_secret_error)?;
        entry.set_password(secret).map_err(map_secret_error)
    }

    fn get(&self, service: &str, account: &str) -> Result<Option<String>, String> {
        let entry = keyring::Entry::new(service, account).map_err(map_secret_error)?;
        match entry.get_password() {
            Ok(pw) => Ok(Some(pw)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(map_secret_error(e)),
        }
    }

    fn delete(&self, service: &str, account: &str) -> Result<(), String> {
        let entry = keyring::Entry::new(service, account).map_err(map_secret_error)?;
        match entry.delete_credential() {
            Ok(()) => Ok(()),
            Err(keyring::Error::NoEntry) => Ok(()), // idempotent delete
            Err(e) => Err(map_secret_error(e)),
        }
    }
}

/// In-memory backend. Test-only: production always uses [`KeyringStore`].
#[cfg(test)]
#[derive(Default)]
pub struct MemoryStore {
    inner: Mutex<HashMap<(String, String), String>>,
}

#[cfg(test)]
impl SecretStore for MemoryStore {
    fn set(&self, service: &str, account: &str, secret: &str) -> Result<(), String> {
        self.inner.lock().map_err(|e| e.to_string())?.insert((service.to_string(), account.to_string()), secret.to_string());
        Ok(())
    }

    fn get(&self, service: &str, account: &str) -> Result<Option<String>, String> {
        Ok(self.inner.lock().map_err(|e| e.to_string())?.get(&(service.to_string(), account.to_string())).cloned())
    }

    fn delete(&self, service: &str, account: &str) -> Result<(), String> {
        self.inner.lock().map_err(|e| e.to_string())?.remove(&(service.to_string(), account.to_string()));
        Ok(())
    }
}

pub struct Secrets<S: SecretStore> {
    store: S,
    service: String,
}

impl<S: SecretStore> Secrets<S> {
    pub fn new(store: S) -> Self {
        Self { store, service: SERVICE.to_string() }
    }

    pub fn set_cf_token(&self, uid: &str, token: &SecretString) -> Result<(), String> {
        self.store.set(&self.service, &cf_entry(uid), token.expose_secret())
    }

    pub fn get_cf_token(&self, uid: &str) -> Result<Option<SecretString>, String> {
        Ok(self.store.get(&self.service, &cf_entry(uid))?.map(SecretString::new))
    }

    pub fn delete_cf_token(&self, uid: &str) -> Result<(), String> {
        self.store.delete(&self.service, &cf_entry(uid))
    }

    pub fn set_remote_token(&self, token: &SecretString) -> Result<(), String> {
        self.store.set(&self.service, REMOTE_ENTRY, token.expose_secret())
    }

    pub fn get_remote_token(&self) -> Result<Option<SecretString>, String> {
        Ok(self.store.get(&self.service, REMOTE_ENTRY)?.map(SecretString::new))
    }

    pub fn delete_remote_token(&self) -> Result<(), String> {
        self.store.delete(&self.service, REMOTE_ENTRY)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_roundtrip() {
        let secrets = Secrets::new(MemoryStore::default());
        secrets.set_cf_token("acct1", &SecretString::new("tok_secret_value".to_string())).unwrap();
        let got = secrets.get_cf_token("acct1").unwrap().expect("stored token reads back");
        assert_eq!(got.expose_secret(), "tok_secret_value");
        secrets.delete_cf_token("acct1").unwrap();
        assert!(secrets.get_cf_token("acct1").unwrap().is_none());
    }

    #[test]
    fn memory_missing_is_none() {
        let secrets = Secrets::new(MemoryStore::default());
        assert!(secrets.get_cf_token("nope").unwrap().is_none());
    }

    #[test]
    fn overwrite_replaces() {
        let secrets = Secrets::new(MemoryStore::default());
        secrets.set_cf_token("a", &SecretString::new("one".to_string())).unwrap();
        secrets.set_cf_token("a", &SecretString::new("two".to_string())).unwrap();
        let got = secrets.get_cf_token("a").unwrap().unwrap();
        assert_eq!(got.expose_secret(), "two");
    }

    #[test]
    fn debug_redacts_secret() {
        let rendered = format!("{:?}", SecretString::new("tok_abc123".to_string()));
        assert!(!rendered.contains("tok_abc123"), "Debug must not leak: {rendered}");
    }

    #[test]
    fn keyring_unavailable_maps_to_actionable_error() {
        let msg = map_secret_error("NoStorageAccess: daemon missing");
        assert!(msg.contains("keyring"), "names the fix: {msg}");
        assert!(msg.contains("plaintext"), "promises no downgrade: {msg}");
        assert!(!msg.contains("tok_"), "must stay usable without secrets");
    }

    #[test]
    fn remote_token_entry_roundtrip() {
        let secrets = Secrets::new(MemoryStore::default());
        secrets.set_remote_token(&SecretString::new("remote-1".to_string())).unwrap();
        let got = secrets.get_remote_token().unwrap().unwrap();
        assert_eq!(got.expose_secret(), "remote-1");
        secrets.delete_remote_token().unwrap();
        assert!(secrets.get_remote_token().unwrap().is_none());
    }
}
