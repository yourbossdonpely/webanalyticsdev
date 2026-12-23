//! Web Analytics Dev by Don PELY — Cloudflare account metadata + zone cache.
//!
//! Metadata only: tokens live in the OS keyring (`secrets.rs`), never here.

use crate::secrets::{SecretStore, Secrets};
use crate::store::{now_ms, uid, SettingsPatch, Store};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CfAccountMeta {
    pub id: String,
    pub label: String,
    /// Last 4 chars of the token, for identification only.
    pub token_hint: String,
    pub account_id: Option<String>,
    pub added_at: i64,
    /// "unverified" | "ok" | "revoked" | "error"
    pub last_status: String,
    pub last_error: Option<String>,
    pub last_sync_at: Option<i64>,
    pub created_at: i64,
}

fn hint_of(token: &str) -> String {
    let chars: Vec<char> = token.chars().collect();
    let start = chars.len().saturating_sub(4);
    chars[start..].iter().collect()
}

impl Store {
    pub fn list_cf_accounts(&self) -> Vec<CfAccountMeta> {
        self.read_doc("cloudflare_accounts.json")
    }

    fn save_cf_account_list(&self, accounts: &Vec<CfAccountMeta>) -> Result<(), String> {
        self.write_doc("cloudflare_accounts.json", accounts)
    }

    pub fn save_cf_account(&self, label: &str, token: &str, account_id: Option<String>) -> Result<CfAccountMeta, String> {
        let mut accounts = self.list_cf_accounts();
        let now = now_ms();
        let meta = CfAccountMeta {
            id: uid("cfacct"),
            label: label.to_string(),
            token_hint: hint_of(token),
            account_id,
            added_at: now,
            last_status: "unverified".to_string(),
            last_error: None,
            last_sync_at: None,
            created_at: now,
        };
        accounts.push(meta.clone());
        self.save_cf_account_list(&accounts)?;
        Ok(meta)
    }

    // TODO(Task 3): consumed by verify/sync commands; remove allow then.
    #[allow(dead_code)]
    pub fn update_cf_account_status(&self, id: &str, status: &str, error: Option<String>) -> Result<(), String> {
        let mut accounts = self.list_cf_accounts();
        if let Some(a) = accounts.iter_mut().find(|a| a.id == id) {
            a.last_status = status.to_string();
            a.last_error = error.map(|e| e.chars().take(200).collect());
        }
        self.save_cf_account_list(&accounts)
    }

    // TODO(Task 3): consumed by sync command; remove allow then.
    #[allow(dead_code)]
    pub fn touch_cf_account_sync(&self, id: &str) -> Result<(), String> {
        let mut accounts = self.list_cf_accounts();
        if let Some(a) = accounts.iter_mut().find(|a| a.id == id) {
            a.last_sync_at = Some(now_ms());
        }
        self.save_cf_account_list(&accounts)
    }

    pub fn remove_cf_account(&self, id: &str) -> Result<(), String> {
        let accounts: Vec<CfAccountMeta> = self.list_cf_accounts().into_iter().filter(|a| a.id != id).collect();
        self.save_cf_account_list(&accounts)
    }
}

/// Move a legacy plaintext `remote_token` from settings.json into the vault.
/// Returns true when a migration actually happened. Idempotent.
pub fn migrate_remote_token_to_keyring<S: SecretStore>(store: &Store, secrets: &Secrets<S>) -> Result<bool, String> {
    let current = store.get_settings().remote_token;
    if current.trim().is_empty() {
        return Ok(false);
    }
    secrets.set_remote_token(&secrecy::SecretString::new(current))?;
    store.save_settings(&SettingsPatch { remote_token: Some(String::new()), ..Default::default() })?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secrets::{MemoryStore, Secrets};
    use crate::store::{now_ms, SettingsPatch, Store};
    use secrecy::ExposeSecret;
    use std::fs;

    fn test_store(tag: &str) -> Store {
        let dir = std::env::temp_dir().join(format!("wadev-cf-{tag}-{}", now_ms()));
        let _ = fs::remove_dir_all(&dir);
        Store::new(dir)
    }

    #[test]
    fn save_lists_and_removes_account() {
        let store = test_store("accounts");
        let saved = store
            .save_cf_account("Client A", "tok_abcdef1234", None)
            .expect("save works");
        assert_eq!(saved.label, "Client A");
        assert_eq!(saved.token_hint, "1234");
        assert_eq!(saved.last_status, "unverified");
        let list = store.list_cf_accounts();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, saved.id);
        // No token field may exist on the metadata struct: serialize and check.
        let json = serde_json::to_string(&list[0]).unwrap();
        assert!(!json.contains("tok_abcdef"), "metadata must never carry the token: {json}");
        store.remove_cf_account(&saved.id).unwrap();
        assert!(store.list_cf_accounts().is_empty());
        let _ = fs::remove_dir_all(store.dir());
    }

    #[test]
    fn remove_missing_is_ok() {
        let store = test_store("accounts-missing");
        store.remove_cf_account("nope").expect("removing a missing account is a no-op");
        let _ = fs::remove_dir_all(store.dir());
    }

    #[test]
    fn remote_token_migrates_to_keyring_and_clears_json() {
        let store = test_store("migrate");
        let secrets = Secrets::new(MemoryStore::default());
        store.save_settings(&SettingsPatch { remote_token: Some("legacy-secret".to_string()), ..Default::default() }).unwrap();
        let migrated = migrate_remote_token_to_keyring(&store, &secrets).unwrap();
        assert!(migrated);
        assert_eq!(store.get_settings().remote_token, "");
        let back = secrets.get_remote_token().unwrap().expect("token now in vault");
        assert_eq!(back.expose_secret(), "legacy-secret");
        // Second run is a no-op.
        assert!(!migrate_remote_token_to_keyring(&store, &secrets).unwrap());
        let _ = fs::remove_dir_all(store.dir());
    }
}
