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

    pub fn update_cf_account_status(&self, id: &str, status: &str, error: Option<String>) -> Result<(), String> {
        let mut accounts = self.list_cf_accounts();
        if let Some(a) = accounts.iter_mut().find(|a| a.id == id) {
            a.last_status = status.to_string();
            a.last_error = error.map(|e| e.chars().take(200).collect());
        }
        self.save_cf_account_list(&accounts)
    }

    pub fn touch_cf_account_sync(&self, id: &str) -> Result<(), String> {
        let mut accounts = self.list_cf_accounts();
        if let Some(a) = accounts.iter_mut().find(|a| a.id == id) {
            a.last_sync_at = Some(now_ms());
        }
        self.save_cf_account_list(&accounts)
    }

    pub fn remove_cf_account(&self, id: &str) -> Result<(), String> {
        let accounts: Vec<CfAccountMeta> = self.list_cf_accounts().into_iter().filter(|a| a.id != id).collect();
        self.save_cf_account_list(&accounts)?;
        // Cascade: drop this account's cached zones (linked Sites/Monitors stay).
        let zones: Vec<CfZone> = self.list_cf_zones(None).into_iter().filter(|z| z.account_id != id).collect();
        self.save_cf_zone_list(&zones)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CfZone {
    pub id: String,
    pub account_id: String,
    /// Cloudflare zone id — stable key for upserts.
    pub zone_id: String,
    pub name: String,
    pub status: String,
    pub paused: bool,
    pub plan: String,
    pub name_servers: Vec<String>,
    pub ssl_mode: Option<String>,
    pub synced_at: i64,
    pub site_id: Option<String>,
    pub monitor_id: Option<String>,
}

impl Store {
    pub fn list_cf_zones(&self, account_id: Option<&str>) -> Vec<CfZone> {
        self.read_doc::<Vec<CfZone>>("cf_zones.json")
            .into_iter()
            .filter(|z| account_id.map(|a| z.account_id == a).unwrap_or(true))
            .collect()
    }

    fn save_cf_zone_list(&self, zones: &Vec<CfZone>) -> Result<(), String> {
        self.write_doc("cf_zones.json", zones)
    }

    /// Upsert fetched zones, preserving link columns. Returns (imported, updated).
    pub fn upsert_cf_zones(&self, account_id: &str, rows: Vec<crate::cloudflare::CfZoneData>) -> Result<(usize, usize), String> {
        let mut zones = self.list_cf_zones(None);
        let now = now_ms();
        let (mut imported, mut updated) = (0, 0);
        for row in rows {
            match zones.iter_mut().find(|z| z.account_id == account_id && z.zone_id == row.zone_id) {
                Some(existing) => {
                    existing.name = row.name;
                    existing.status = row.status;
                    existing.paused = row.paused;
                    existing.plan = row.plan;
                    existing.name_servers = row.name_servers;
                    existing.synced_at = now;
                    updated += 1;
                }
                None => {
                    zones.push(CfZone {
                        id: uid("cfzone"),
                        account_id: account_id.to_string(),
                        zone_id: row.zone_id,
                        name: row.name,
                        status: row.status,
                        paused: row.paused,
                        plan: row.plan,
                        name_servers: row.name_servers,
                        ssl_mode: None,
                        synced_at: now,
                        site_id: None,
                        monitor_id: None,
                    });
                    imported += 1;
                }
            }
        }
        self.save_cf_zone_list(&zones)?;
        Ok((imported, updated))
    }

    /// Drop cached rows absent from a fully successful sync. Returns pruned count.
    pub fn prune_cf_zones(&self, account_id: &str, live_zone_ids: &[String]) -> Result<usize, String> {
        let before = self.list_cf_zones(None);
        let kept: Vec<CfZone> = before
            .into_iter()
            .filter(|z| z.account_id != account_id || live_zone_ids.iter().any(|id| id == &z.zone_id))
            .collect();
        let pruned = self.list_cf_zones(Some(account_id)).len().saturating_sub(
            kept.iter().filter(|z| z.account_id == account_id).count(),
        );
        self.save_cf_zone_list(&kept)?;
        Ok(pruned)
    }

    // TODO(Task 5): consumed by import commands; remove allow then.
    #[allow(dead_code)]
    pub fn link_cf_zone_site(&self, zone_row_id: &str, site_id: &str) -> Result<(), String> {
        let mut zones = self.list_cf_zones(None);
        if let Some(z) = zones.iter_mut().find(|z| z.id == zone_row_id) {
            z.site_id = Some(site_id.to_string());
        }
        self.save_cf_zone_list(&zones)
    }

    // TODO(Task 5): consumed by import commands; remove allow then.
    #[allow(dead_code)]
    pub fn link_cf_zone_monitor(&self, zone_row_id: &str, monitor_id: &str) -> Result<(), String> {
        let mut zones = self.list_cf_zones(None);
        if let Some(z) = zones.iter_mut().find(|z| z.id == zone_row_id) {
            z.monitor_id = Some(monitor_id.to_string());
        }
        self.save_cf_zone_list(&zones)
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
    fn upsert_preserves_links_and_prune_needs_full_sync() {
        use crate::cloudflare::CfZoneData;
        let store = test_store("zonecache");
        let acct = store.save_cf_account("A", "tok_x", None).unwrap();
        let rows = |names: &[&str]| {
            names.iter().map(|n| CfZoneData {
                zone_id: format!("z-{n}"),
                name: (*n).to_string(),
                status: "active".to_string(),
                paused: false,
                plan: "Free".to_string(),
                name_servers: vec![],
            }).collect::<Vec<_>>()
        };
        let r1 = store.upsert_cf_zones(&acct.id, rows(&["a.com", "b.com"])).unwrap();
        assert_eq!((r1.0, r1.1), (2, 0)); // (imported, updated)
        store.link_cf_zone_site(
            &store.list_cf_zones(Some(&acct.id))[0].id,
            "site-1",
        ).unwrap();
        // Re-upsert with changed status: updates, keeps the link.
        let mut changed = rows(&["a.com"]);
        changed[0].status = "pending".to_string();
        let r2 = store.upsert_cf_zones(&acct.id, changed).unwrap();
        assert_eq!((r2.0, r2.1), (0, 1));
        let kept = store.list_cf_zones(Some(&acct.id)).into_iter().find(|z| z.name == "a.com").unwrap();
        assert_eq!(kept.status, "pending");
        assert_eq!(kept.site_id.as_deref(), Some("site-1"));
        // Prune drops only rows absent from the live set.
        let pruned = store.prune_cf_zones(&acct.id, &["z-a.com".to_string()]).unwrap();
        assert_eq!(pruned, 1);
        assert_eq!(store.list_cf_zones(Some(&acct.id)).len(), 1);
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
