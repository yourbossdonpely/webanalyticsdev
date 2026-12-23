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

    /// Swap the stored hint after a successful re-verify (zones/links untouched).
    pub fn update_cf_token_hint(&self, id: &str, token: &str) -> Result<(), String> {
        let mut accounts = self.list_cf_accounts();
        if let Some(a) = accounts.iter_mut().find(|a| a.id == id) {
            a.token_hint = hint_of(token);
        }
        self.save_cf_account_list(&accounts)
    }

    pub fn rename_cf_account(&self, id: &str, label: &str) -> Result<CfAccountMeta, String> {
        if label.trim().is_empty() {
            return Err("Account label is required.".to_string());
        }
        let mut accounts = self.list_cf_accounts();
        let found = accounts.iter_mut().find(|a| a.id == id);
        match found {
            Some(a) => {
                a.label = label.trim().to_string();
                let out = a.clone();
                self.save_cf_account_list(&accounts)?;
                Ok(out)
            }
            None => Err("Cloudflare account not found.".to_string()),
        }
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
    #[serde(default)]
    pub development_mode: bool,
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
                    // Preserve known settings when this fetch failed (None).
                    if let Some(s) = row.settings {
                        existing.ssl_mode = Some(s.ssl_mode);
                        existing.development_mode = s.development_mode;
                    }
                    existing.synced_at = now;
                    updated += 1;
                }
                None => {
                    let settings = row.settings;
                    zones.push(CfZone {
                        id: uid("cfzone"),
                        account_id: account_id.to_string(),
                        zone_id: row.zone_id,
                        name: row.name,
                        status: row.status,
                        paused: row.paused,
                        plan: row.plan,
                        name_servers: row.name_servers,
                        ssl_mode: settings.as_ref().map(|s| s.ssl_mode.clone()),
                        development_mode: settings.map(|s| s.development_mode).unwrap_or(false),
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

    pub fn link_cf_zone_site(&self, zone_row_id: &str, site_id: &str) -> Result<(), String> {
        let mut zones = self.list_cf_zones(None);
        if let Some(z) = zones.iter_mut().find(|z| z.id == zone_row_id) {
            z.site_id = Some(site_id.to_string());
        }
        self.save_cf_zone_list(&zones)
    }

    pub fn link_cf_zone_monitor(&self, zone_row_id: &str, monitor_id: &str) -> Result<(), String> {
        let mut zones = self.list_cf_zones(None);
        if let Some(z) = zones.iter_mut().find(|z| z.id == zone_row_id) {
            z.monitor_id = Some(monitor_id.to_string());
        }
        self.save_cf_zone_list(&zones)
    }

    pub fn clear_cf_links_for_site(&self, site_id: &str) -> Result<(), String> {
        let mut zones = self.list_cf_zones(None);
        for z in zones.iter_mut().filter(|z| z.site_id.as_deref() == Some(site_id)) {
            z.site_id = None;
        }
        self.save_cf_zone_list(&zones)
    }

    pub fn clear_cf_links_for_monitor(&self, monitor_id: &str) -> Result<(), String> {
        let mut zones = self.list_cf_zones(None);
        for z in zones.iter_mut().filter(|z| z.monitor_id.as_deref() == Some(monitor_id)) {
            z.monitor_id = None;
        }
        self.save_cf_zone_list(&zones)
    }

    fn find_cf_zone(&self, zone_row_id: &str) -> Result<CfZone, String> {
        self.list_cf_zones(None).into_iter().find(|z| z.id == zone_row_id).ok_or_else(|| "Zone not found — sync the account again.".to_string())
    }

    /// Import a zone as a tracked Site (dedupe by lowercased domain).
    pub fn import_cf_zone_site(&self, zone_row_id: &str) -> Result<CfImportOutcome, String> {
        let zone = self.find_cf_zone(zone_row_id)?;
        let domain = zone.name.trim().to_lowercase();
        if let Some(existing) = self.list_sites().into_iter().find(|s| s.domain == domain) {
            self.link_cf_zone_site(&zone.id, &existing.id)?;
            return Ok(CfImportOutcome { target_id: existing.id, created: false });
        }
        let site = self.add_site(&domain, &zone.name, "UTC")?;
        self.link_cf_zone_site(&zone.id, &site.id)?;
        Ok(CfImportOutcome { target_id: site.id, created: true })
    }

    /// Import a zone as an uptime Monitor on its apex URL (dedupe by URL).
    pub fn import_cf_zone_monitor(&self, zone_row_id: &str) -> Result<CfImportOutcome, String> {
        let zone = self.find_cf_zone(zone_row_id)?;
        let url = format!("https://{}", zone.name.trim().to_lowercase());
        if let Some(existing) = self.list_monitors().into_iter().find(|m| m.url.to_lowercase() == url) {
            self.link_cf_zone_monitor(&zone.id, &existing.id)?;
            return Ok(CfImportOutcome { target_id: existing.id, created: false });
        }
        let monitor = self.add_monitor(&zone.name, &url, 60, 10000, 200)?;
        self.link_cf_zone_monitor(&zone.id, &monitor.id)?;
        Ok(CfImportOutcome { target_id: monitor.id, created: true })
    }

    /// Bulk import; per-zone failures are collected, never fatal.
    pub fn import_cf_zones(&self, zone_ids: &[String], kind: CfImportKind) -> CfBulkResult {
        let mut out = CfBulkResult { created: 0, reused: 0, failed: vec![] };
        for id in zone_ids {
            let row = self.list_cf_zones(None).into_iter().find(|z| &z.id == id);
            let Some(zone) = row else {
                out.failed.push(id.clone());
                continue;
            };
            let result = match kind {
                CfImportKind::Site => self.import_cf_zone_site(&zone.id),
                CfImportKind::Monitor => self.import_cf_zone_monitor(&zone.id),
            };
            match result {
                Ok(o) => if o.created { out.created += 1 } else { out.reused += 1 },
                Err(_) => out.failed.push(zone.name.clone()),
            }
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CfImportKind {
    Site,
    Monitor,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CfImportOutcome {
    pub target_id: String,
    pub created: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CfBulkResult {
    pub created: usize,
    pub reused: usize,
    pub failed: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CfTrafficCacheEntry {
    pub fetched_at: i64,
    pub traffic: crate::cloudflare::CfTraffic,
}

impl Store {
    pub fn read_cf_traffic(&self) -> std::collections::HashMap<String, CfTrafficCacheEntry> {
        self.read_doc("cf_traffic_cache.json")
    }

    fn save_cf_traffic(&self, cache: &std::collections::HashMap<String, CfTrafficCacheEntry>) -> Result<(), String> {
        self.write_doc("cf_traffic_cache.json", cache)
    }

    pub fn write_cf_traffic_row(&self, zone_tag: &str, days: u32, traffic: crate::cloudflare::CfTraffic, now_ms: i64) -> Result<(), String> {
        let mut cache = self.read_cf_traffic();
        cache.insert(crate::cloudflare::traffic_cache_key(zone_tag, days), CfTrafficCacheEntry { fetched_at: now_ms, traffic });
        // Bound growth: keep the newest 2000 entries.
        if cache.len() > 2000 {
            let mut keys: Vec<(String, i64)> = cache.iter().map(|(k, v)| (k.clone(), v.fetched_at)).collect();
            keys.sort_by_key(|(_, t)| *t);
            for (k, _) in keys.iter().take(cache.len() - 2000) {
                cache.remove(k);
            }
        }
        self.save_cf_traffic(&cache)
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
    fn retoken_updates_hint_keeps_zones_and_links() {
        let store = test_store("retoken");
        let acct = store.save_cf_account("A", "tok_old", None).unwrap();
        let data = crate::cloudflare::CfZoneData {
            zone_id: "z1".to_string(),
            name: "a.com".to_string(),
            status: "active".to_string(),
            paused: false,
            plan: "Free".to_string(),
            name_servers: vec![],
            settings: None,
        };
        store.upsert_cf_zones(&acct.id, vec![data]).unwrap();
        let row = store.list_cf_zones(Some(&acct.id))[0].id.clone();
        store.link_cf_zone_site(&row, "site-9").unwrap();
        store.update_cf_token_hint(&acct.id, "brand_new_token_zz99").unwrap();
        let kept = store.list_cf_accounts().into_iter().find(|a| a.id == acct.id).unwrap();
        assert_eq!(kept.token_hint, "zz99");
        assert_eq!(kept.label, "A");
        let zone = store.list_cf_zones(Some(&acct.id));
        assert_eq!(zone.len(), 1);
        assert_eq!(zone[0].site_id.as_deref(), Some("site-9"));
        let _ = fs::remove_dir_all(store.dir());
    }

    #[test]
    fn remove_missing_is_ok() {
        let store = test_store("accounts-missing");
        store.remove_cf_account("nope").expect("removing a missing account is a no-op");
        let _ = fs::remove_dir_all(store.dir());
    }

    #[test]
    fn rename_updates_label_keeps_rest() {
        let store = test_store("rename");
        let acct = store.save_cf_account("Old", "tok_x", None).unwrap();
        store.rename_cf_account(&acct.id, "New Label").unwrap();
        let kept = store.list_cf_accounts().into_iter().find(|a| a.id == acct.id).unwrap();
        assert_eq!(kept.label, "New Label");
        assert_eq!(kept.token_hint, acct.token_hint);
        assert!(store.rename_cf_account("nope", "X").is_err());
        let _ = fs::remove_dir_all(store.dir());
    }

    fn seeded_zone(store: &Store, domain: &str) -> String {
        let acct = store.save_cf_account("A", "tok_x", None).unwrap();
        let data = crate::cloudflare::CfZoneData {
            zone_id: format!("z-{domain}"),
            name: domain.to_string(),
            status: "active".to_string(),
            paused: false,
            plan: "Free".to_string(),
            name_servers: vec![],
            settings: None,
        };
        store.upsert_cf_zones(&acct.id, vec![data]).unwrap();
        store.list_cf_zones(Some(&acct.id))[0].id.clone()
    }

    #[test]
    fn import_reuses_existing_site_case_insensitive() {
        let store = test_store("import-site");
        let site = store.add_site("Example.COM", "", "").unwrap();
        let zone_row = seeded_zone(&store, "example.com");
        let out = store.import_cf_zone_site(&zone_row).unwrap();
        assert!(!out.created);
        assert_eq!(out.target_id, site.id);
        assert_eq!(store.list_sites().len(), 1);
        let zone = store.list_cf_zones(None).into_iter().find(|z| z.id == zone_row).unwrap();
        assert_eq!(zone.site_id.as_deref(), Some(site.id.as_str()));
        let _ = fs::remove_dir_all(store.dir());
    }

    #[test]
    fn import_creates_site_when_missing() {
        let store = test_store("import-site-new");
        let zone_row = seeded_zone(&store, "new.com");
        let out = store.import_cf_zone_site(&zone_row).unwrap();
        assert!(out.created);
        assert_eq!(store.list_sites()[0].domain, "new.com");
        let _ = fs::remove_dir_all(store.dir());
    }

    #[test]
    fn import_reuses_existing_monitor_by_url() {
        let store = test_store("import-mon");
        let mon = store.add_monitor("m", "https://example.com", 60, 10000, 200).unwrap();
        let zone_row = seeded_zone(&store, "example.com");
        let out = store.import_cf_zone_monitor(&zone_row).unwrap();
        assert!(!out.created);
        assert_eq!(out.target_id, mon.id);
        assert_eq!(store.list_monitors().len(), 1);
        let _ = fs::remove_dir_all(store.dir());
    }

    #[test]
    fn remove_site_and_monitor_clear_cf_links() {
        let store = test_store("import-unlink");
        let zone_row = seeded_zone(&store, "example.com");
        let site_out = store.import_cf_zone_site(&zone_row).unwrap();
        let mon_out = store.import_cf_zone_monitor(&zone_row).unwrap();
        store.remove_site(&site_out.target_id).unwrap();
        store.remove_monitor(&mon_out.target_id).unwrap();
        let zone = store.list_cf_zones(None).into_iter().find(|z| z.id == zone_row).unwrap();
        assert!(zone.site_id.is_none() && zone.monitor_id.is_none());
        let _ = fs::remove_dir_all(store.dir());
    }

    #[test]
    fn upsert_ssl_preserved_on_none() {
        use crate::cloudflare::CfZoneData;
        let store = test_store("zonessl");
        let acct = store.save_cf_account("A", "tok_x", None).unwrap();
        let row = |ssl: Option<String>| CfZoneData {
            zone_id: "z1".to_string(),
            name: "a.com".to_string(),
            status: "active".to_string(),
            paused: false,
            plan: "Free".to_string(),
            name_servers: vec![],
            settings: ssl.map(|ssl_mode| crate::cloudflare::CfZoneSettings { ssl_mode, development_mode: false }),
        };
        store.upsert_cf_zones(&acct.id, vec![row(Some("full".to_string()))]).unwrap();
        // A later sync whose settings fetch failed must not clobber the known value.
        store.upsert_cf_zones(&acct.id, vec![row(None)]).unwrap();
        let kept = &store.list_cf_zones(Some(&acct.id))[0];
        assert_eq!(kept.ssl_mode.as_deref(), Some("full"));
        let _ = fs::remove_dir_all(store.dir());
    }

    #[test]
    fn bulk_import_is_idempotent() {
        let store = test_store("import-bulk");
        let z1 = seeded_zone(&store, "a.com");
        let z2 = seeded_zone(&store, "b.com");
        let ids = vec![z1, z2];
        let first = store.import_cf_zones(&ids, CfImportKind::Site);
        assert_eq!((first.created, first.reused), (2, 0));
        assert!(first.failed.is_empty());
        let second = store.import_cf_zones(&ids, CfImportKind::Site);
        assert_eq!((second.created, second.reused), (0, 2));
        assert_eq!(store.list_sites().len(), 2);
        let missing = store.import_cf_zones(&["nope".to_string()], CfImportKind::Site);
        assert_eq!(missing.failed, vec!["nope".to_string()]);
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
                settings: None,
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
