//! Web Analytics Dev by Don PELY — Tauri application entry.
//!
//! Owns the window, the file store, the local collector, the uptime engine
//! and desktop notifications. The React UI talks to all of it via commands.

mod analytics;
mod cloudflare;
mod collector;
mod demo;
mod export;
mod monitor;
mod remote;
mod secrets;
mod store;
mod store_cf;

use collector::Collector;
use secrecy::ExposeSecret;
use serde::Serialize;
use std::sync::{Arc, Mutex};
use store::{CheckRow, EventRow, Funnel, FunnelStep, Incident, Monitor, MonitorPatch, Settings, SettingsPatch, Site, Store};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_notification::NotificationExt;

struct AppState {
    store: Arc<Mutex<Store>>,
    collector: Mutex<Collector>,
    secrets: secrets::Secrets<secrets::KeyringStore>,
}

fn with_store<T>(state: &State<'_, AppState>, f: impl for<'s> FnOnce(&'s Store) -> Result<T, String>) -> Result<T, String> {
    let store = state.store.lock().map_err(|e| e.to_string())?;
    f(&store)
}

// ---------- sites & analytics ----------

#[tauri::command]
fn sites_list(state: State<'_, AppState>) -> Result<Vec<Site>, String> {
    with_store(&state, |s| Ok(s.list_sites()))
}

#[tauri::command]
fn sites_add(state: State<'_, AppState>, domain: String, name: String, timezone: String) -> Result<Site, String> {
    with_store(&state, |s| s.add_site(&domain, &name, &timezone))
}

#[tauri::command]
fn sites_remove(state: State<'_, AppState>, id: String) -> Result<Vec<Site>, String> {
    with_store(&state, |s| s.remove_site(&id))
}

#[tauri::command]
fn sites_snippet(state: State<'_, AppState>, domain: String) -> Result<String, String> {
    with_store(&state, |s| {
        let port = s.get_settings().collector_port;
        Ok(format!(r#"<script defer src="http://127.0.0.1:{port}/t.js" data-site="{domain}"></script>"#))
    })
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct AnalyticsFilter {
    field: String,
    value: String,
}

fn event_field<'a>(e: &'a EventRow, field: &str) -> &'a str {
    match field {
        "site" => &e.site,
        "kind" => &e.kind,
        "name" => &e.name,
        "path" => &e.path,
        "source" => &e.source,
        "medium" => &e.medium,
        "campaign" => &e.campaign,
        "device" => &e.device,
        "browser" => &e.browser,
        "country" => &e.country,
        _ => "",
    }
}

#[tauri::command]
fn analytics_query(
    state: State<'_, AppState>,
    site: Option<String>,
    days: Option<i64>,
    filter: Option<AnalyticsFilter>,
) -> Result<analytics::DashboardData, String> {
    with_store(&state, |s| {
        let days = days.unwrap_or(30);
        let mut events = s.load_events(site.as_deref(), days * 2 + 1);
        if let Some(f) = filter {
            events.retain(|e| event_field(e, &f.field) == f.value);
        }
        Ok(analytics::query_dashboard(&events, days))
    })
}

#[tauri::command]
fn funnels_list(state: State<'_, AppState>, site: Option<String>) -> Result<Vec<Funnel>, String> {
    with_store(&state, |s| Ok(s.list_funnels(site.as_deref())))
}

#[tauri::command]
fn funnels_add(
    state: State<'_, AppState>,
    site: String,
    name: String,
    steps: Vec<FunnelStep>,
) -> Result<Funnel, String> {
    with_store(&state, |s| s.add_funnel(&site, &name, steps))
}

#[tauri::command]
fn funnels_remove(state: State<'_, AppState>, id: String) -> Result<Vec<Funnel>, String> {
    with_store(&state, |s| s.remove_funnel(&id))
}

#[tauri::command]
fn funnel_report(
    state: State<'_, AppState>,
    id: String,
    days: Option<i64>,
) -> Result<analytics::FunnelReport, String> {
    with_store(&state, |s| {
        let funnel = s.list_funnels(None).into_iter().find(|f| f.id == id).ok_or("Funnel not found.")?;
        let days = days.unwrap_or(30).clamp(1, 365);
        let events = s.load_events(Some(&funnel.site), days);
        let steps: Vec<(String, String)> = funnel.steps.into_iter().map(|st| (st.kind, st.match_)).collect();
        Ok(analytics::funnel_report(&events, &steps))
    })
}

#[tauri::command]
fn sites_snippet_remote(state: State<'_, AppState>, domain: String) -> Result<String, String> {
    with_store(&state, |s| {
        let base = s.get_settings().remote_url;
        if base.is_empty() {
            return Err("Remote collector is not configured yet (Settings → Remote collector).".to_string());
        }
        Ok(format!(r#"<script defer src="{base}/t.js" data-site="{domain}"></script>"#))
    })
}

#[tauri::command]
fn remote_sync(state: State<'_, AppState>) -> Result<remote::SyncResult, String> {
    let (url, json_token, since) = with_store(&state, |s| {
        let g = s.get_settings();
        Ok((g.remote_url, g.remote_token, g.remote_last_sync))
    })?;
    // Vault first; JSON only as a belt-and-braces fallback for unmigrated installs.
    let vault_token = state.secrets.get_remote_token().map_err(|e| e.to_string())?;
    let token = vault_token.map(|t| t.expose_secret().clone()).unwrap_or(json_token);
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|e| e.to_string())?;
    // Event appends are lock-free and atomic; only the cursor write below locks.
    let store = state.store.lock().map_err(|e| e.to_string())?.clone();
    let result = remote::sync_from_remote(&store, &client, &url, &token, since)?;
    with_store(&state, |s| {
        s.save_settings(&SettingsPatch { remote_last_sync: Some(result.latest.max(since)), ..Default::default() })?;
        Ok(result)
    })
}

#[tauri::command]
fn analytics_realtime(state: State<'_, AppState>) -> Result<analytics::RealtimeData, String> {
    with_store(&state, |s| Ok(analytics::query_realtime(&s.load_events(None, 1), 5)))
}

#[tauri::command]
fn export_csv(
    state: State<'_, AppState>,
    site: Option<String>,
    days: Option<i64>,
    filter: Option<AnalyticsFilter>,
    granularity: Option<String>,
) -> Result<export::ExportResult, String> {
    with_store(&state, |s| {
        let days = days.unwrap_or(30).clamp(1, 365);
        let mut events = s.load_events(site.as_deref(), days);
        if let Some(f) = filter {
            events.retain(|e| event_field(e, &f.field) == f.value);
        }
        let granular = granularity.as_deref().unwrap_or("timeseries");
        Ok(if granular == "events" {
            export::export_events(&events, site.as_deref(), days)
        } else {
            export::export_timeseries(&events, site.as_deref(), days)
        })
    })
}

// ---------- monitors ----------

#[tauri::command]
fn monitors_list(state: State<'_, AppState>) -> Result<Vec<Monitor>, String> {
    with_store(&state, |s| Ok(s.list_monitors()))
}

#[tauri::command]
fn monitors_add(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
    url: String,
    interval_sec: u64,
    timeout_ms: u64,
) -> Result<Monitor, String> {
    let monitor = with_store(&state, |s| s.add_monitor(&name, &url, interval_sec, timeout_ms, 200))?;
    // First check runs immediately on a background thread so the UI stays snappy.
    let app_clone = app.clone();
    let store_clone = state.store.clone();
    let id = monitor.id.clone();
    std::thread::spawn(move || {
        let client = match reqwest::blocking::Client::builder().build() {
            Ok(c) => c,
            Err(_) => return,
        };
        monitor::run_check(&app_clone, &store_clone, &client, &id);
    });
    Ok(monitor)
}

#[tauri::command]
fn monitors_update(state: State<'_, AppState>, id: String, patch: MonitorPatch) -> Result<Monitor, String> {
    with_store(&state, |s| s.patch_monitor(&id, &patch))
}

#[tauri::command]
fn monitors_remove(state: State<'_, AppState>, id: String) -> Result<Vec<Monitor>, String> {
    with_store(&state, |s| s.remove_monitor(&id))
}

#[tauri::command]
fn monitors_check(app: AppHandle, state: State<'_, AppState>, id: Option<String>) -> Result<bool, String> {
    let client = reqwest::blocking::Client::builder().build().map_err(|e| e.to_string())?;
    match id {
        Some(one) => {
            monitor::run_check(&app, &state.store, &client, &one);
        }
        None => {
            let ids: Vec<String> = with_store(&state, |s| {
                Ok(s.list_monitors().into_iter().filter(|m| m.enabled).map(|m| m.id).collect())
            })?;
            for id in ids {
                monitor::run_check(&app, &state.store, &client, &id);
            }
        }
    }
    Ok(true)
}

#[tauri::command]
fn monitors_stats(state: State<'_, AppState>, hours: Option<i64>) -> Result<Vec<monitor::MonitorStats>, String> {
    with_store(&state, |s| Ok(monitor::stats_for(s, hours.unwrap_or(24))))
}

#[tauri::command]
fn monitors_checks(
    state: State<'_, AppState>,
    monitor_id: Option<String>,
    hours: Option<i64>,
) -> Result<Vec<CheckRow>, String> {
    with_store(&state, |s| Ok(s.load_checks(monitor_id.as_deref(), hours.unwrap_or(72))))
}

#[tauri::command]
fn incidents_list(state: State<'_, AppState>) -> Result<Vec<Incident>, String> {
    with_store(&state, |s| Ok(s.list_incidents()))
}

// ---------- settings & maintenance ----------

#[tauri::command]
fn settings_get(state: State<'_, AppState>) -> Result<Settings, String> {
    with_store(&state, |s| Ok(s.get_settings()))
}

/// Routes a settings patch's remote token into the vault (never JSON).
/// An explicitly emptied token deletes the vault entry: clearing revokes.
fn apply_remote_token_patch(
    secrets: &secrets::Secrets<impl secrets::SecretStore>,
    patch: &mut SettingsPatch,
) -> Result<(), String> {
    if let Some(token) = patch.remote_token.take() {
        if token.trim().is_empty() {
            secrets.delete_remote_token()?;
        } else {
            secrets.set_remote_token(&secrecy::SecretString::new(token.trim().to_string()))?;
        }
        patch.remote_token = Some(String::new());
    }
    Ok(())
}

#[tauri::command]
fn settings_save(state: State<'_, AppState>, mut patch: SettingsPatch) -> Result<Settings, String> {
    apply_remote_token_patch(&state.secrets, &mut patch)?;
    let next = with_store(&state, |s| s.save_settings(&patch))?;
    // Restart the collector so port/enabled changes apply immediately.
    let store = state.store.lock().map_err(|e| e.to_string())?.clone();
    let mut collector = state.collector.lock().map_err(|e| e.to_string())?;
    collector.stop();
    if next.collector_enabled {
        *collector = Collector::start(store, next.collector_port);
    }
    Ok(next)
}

#[tauri::command]
fn notify_test(app: AppHandle) -> Result<bool, String> {
    app.notification()
        .builder()
        .title("Web Analytics Dev")
        .body("Desktop notifications are working. We will alert you here if a site goes down.")
        .show()
        .map_err(|e| e.to_string())?;
    Ok(true)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct CollectorStatus {
    running: bool,
    port: Option<u16>,
}

#[tauri::command]
fn collector_status(state: State<'_, AppState>) -> Result<CollectorStatus, String> {
    let collector = state.collector.lock().map_err(|e| e.to_string())?;
    Ok(CollectorStatus { running: collector.port().is_some(), port: collector.port() })
}

#[tauri::command]
fn demo_seed(state: State<'_, AppState>, app: AppHandle) -> Result<bool, String> {
    with_store(&state, |s| {
        demo::seed_demo(s);
        Ok(true)
    })?;
    let store = state.store.lock().map_err(|e| e.to_string())?.clone();
    monitor::emit_monitors(&app, &store);
    Ok(true)
}

// ---------- Cloudflare accounts ----------

#[tauri::command]
fn cf_accounts_list(state: State<'_, AppState>) -> Result<Vec<store_cf::CfAccountMeta>, String> {
    with_store(&state, |s| Ok(s.list_cf_accounts()))
}

#[tauri::command]
fn cf_account_save(state: State<'_, AppState>, label: String, token: String) -> Result<store_cf::CfAccountMeta, String> {
    if label.trim().is_empty() {
        return Err("Account label is required.".to_string());
    }
    if token.trim().is_empty() {
        return Err("API token is required.".to_string());
    }
    let meta = with_store(&state, |s| s.save_cf_account(label.trim(), token.trim(), None))?;
    // Keyring second: if it fails, roll the metadata back so no half-account remains.
    if let Err(e) = state.secrets.set_cf_token(&meta.id, &secrecy::SecretString::new(token.trim().to_string())) {
        let _ = with_store(&state, |s| s.remove_cf_account(&meta.id));
        return Err(e);
    }
    Ok(meta)
}

#[tauri::command]
fn cf_account_rename(state: State<'_, AppState>, id: String, label: String) -> Result<store_cf::CfAccountMeta, String> {
    with_store(&state, |s| s.rename_cf_account(&id, &label))
}

#[tauri::command]
fn cf_account_remove(state: State<'_, AppState>, id: String) -> Result<bool, String> {
    let _ = state.secrets.delete_cf_token(&id);
    with_store(&state, |s| {
        s.remove_cf_account(&id)?;
        Ok(true)
    })
}

#[tauri::command]
fn cf_account_retoken(state: State<'_, AppState>, id: String, token: String) -> Result<store_cf::CfAccountMeta, String> {
    if token.trim().is_empty() {
        return Err("API token is required.".to_string());
    }
    // Verify before touching anything: a bad token must not evict a working one.
    let candidate = secrecy::SecretString::new(token.trim().to_string());
    let client = cloudflare::CfClient::new(&candidate)?;
    client.verify().map_err(|message| {
        let _ = with_store(&state, |s| s.update_cf_account_status(&id, "error", Some(message.clone())));
        message
    })?;
    state.secrets.set_cf_token(&id, &candidate).map_err(|e| e.to_string())?;
    with_store(&state, |s| {
        s.update_cf_token_hint(&id, token.trim())?;
        s.update_cf_account_status(&id, "ok", None)?;
        s.list_cf_accounts().into_iter().find(|a| a.id == id).ok_or_else(|| "Cloudflare account not found.".to_string())
    })
}

#[tauri::command]
fn cf_account_test(state: State<'_, AppState>, id: String) -> Result<bool, String> {
    let token = state.secrets.get_cf_token(&id).map_err(|e| e.to_string())?
        .ok_or_else(|| "No token stored for this account — reconnect it.".to_string())?;
    let client = cloudflare::CfClient::new(&token)?;
    match client.verify() {
        Ok(_) => {
            with_store(&state, |s| s.update_cf_account_status(&id, "ok", None))?;
            Ok(true)
        }
        Err(message) => {
            let revoked = message.contains("rejected");
            with_store(&state, |s| {
                s.update_cf_account_status(&id, if revoked { "revoked" } else { "error" }, Some(message.clone()))
            })?;
            Err(message)
        }
    }
}

#[tauri::command]
fn cf_zones_list(state: State<'_, AppState>, account_id: Option<String>) -> Result<Vec<store_cf::CfZone>, String> {
    with_store(&state, |s| Ok(s.list_cf_zones(account_id.as_deref())))
}

#[tauri::command]
fn cf_zones_sync(state: State<'_, AppState>, account_id: String) -> Result<cloudflare::CfSyncResult, String> {
    cloudflare::sync_zones(&state.store, &state.secrets, &account_id)
}

#[tauri::command]
fn cf_zone_import_site(state: State<'_, AppState>, zone_id: String) -> Result<store_cf::CfImportOutcome, String> {
    with_store(&state, |s| s.import_cf_zone_site(&zone_id))
}

#[tauri::command]
fn cf_zone_import_monitor(state: State<'_, AppState>, app: AppHandle, zone_id: String) -> Result<store_cf::CfImportOutcome, String> {
    let outcome = with_store(&state, |s| s.import_cf_zone_monitor(&zone_id))?;
    if outcome.created {
        // First check runs immediately on a background thread, like monitors_add.
        let app_clone = app.clone();
        let store_clone = state.store.clone();
        let id = outcome.target_id.clone();
        std::thread::spawn(move || {
            let client = match reqwest::blocking::Client::builder().build() {
                Ok(c) => c,
                Err(_) => return,
            };
            monitor::run_check(&app_clone, &store_clone, &client, &id);
        });
    }
    Ok(outcome)
}

#[tauri::command]
fn cf_zones_import(state: State<'_, AppState>, zone_ids: Vec<String>, kind: String) -> Result<store_cf::CfBulkResult, String> {
    let parsed = match kind.as_str() {
        "site" => store_cf::CfImportKind::Site,
        "monitor" => store_cf::CfImportKind::Monitor,
        _ => return Err("Import kind must be \"site\" or \"monitor\".".to_string()),
    };
    with_store(&state, |s| Ok(s.import_cf_zones(&zone_ids, parsed)))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct CfTrafficResult {
    traffic: Vec<cloudflare::CfTraffic>,
    stale: bool,
}

#[tauri::command]
fn cf_traffic(state: State<'_, AppState>, account_id: String, days: u32) -> Result<CfTrafficResult, String> {
    let days = days.clamp(1, 90);
    // Phase 1 (locked, fast): snapshot cached zone tags + traffic cache.
    let (tags, cache) = with_store(&state, |s| {
        let tags: Vec<String> = s.list_cf_zones(Some(&account_id)).into_iter().map(|z| z.zone_id).collect();
        Ok((tags, s.read_cf_traffic()))
    })?;
    if tags.is_empty() {
        return Err("No cached zones for this account — sync zones first.".to_string());
    }
    // Phase 2 (unlocked): token is optional — fresh cache serves without one.
    let token = state.secrets.get_cf_token(&account_id).map_err(|e| e.to_string())?;
    let client = match token {
        Some(t) => Some(cloudflare::CfClient::new(&t)?),
        None => None,
    };
    let now = store::now_ms();
    let resolved = cloudflare::resolve_traffic(&tags, &cache, days, now, |missing| match &client {
        Some(c) => c.zone_traffic(missing, days),
        None => Err("No token stored for this account — reconnect it.".to_string()),
    });
    if resolved.rows.is_empty() {
        // Nothing to show at all: surface the fetch error instead of an empty stale shell.
        return Err(resolved.fetch_error.unwrap_or_else(|| "No traffic data available.".to_string()));
    }
    // Phase 3 (locked, fast): persist fresh rows.
    with_store(&state, |s| {
        for row in &resolved.fresh {
            s.write_cf_traffic_row(&row.zone_tag, days, row.clone(), now)?;
        }
        Ok(CfTrafficResult { traffic: resolved.rows, stale: resolved.stale })
    })
}

#[tauri::command]
fn data_reset(state: State<'_, AppState>, app: AppHandle) -> Result<bool, String> {
    // Wipe the vault first: "Erase all data" must not leave tokens behind.
    // A failed delete of one entry must not abort deletion of the others.
    let accounts = with_store(&state, |s| Ok(s.list_cf_accounts())).unwrap_or_default();
    for a in &accounts {
        let _ = state.secrets.delete_cf_token(&a.id);
    }
    let _ = state.secrets.delete_remote_token();
    with_store(&state, |s| {
        s.reset_all();
        Ok(true)
    })?;
    let store = state.store.lock().map_err(|e| e.to_string())?.clone();
    monitor::emit_monitors(&app, &store);
    Ok(true)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct AppInfo {
    name: String,
    version: String,
    author: String,
    platform: String,
}

#[tauri::command]
fn app_info(app: AppHandle) -> Result<AppInfo, String> {
    Ok(AppInfo {
        name: "Web Analytics Dev".to_string(),
        version: app.package_info().version.to_string(),
        author: "Don PELY".to_string(),
        platform: std::env::consts::OS.to_string(),
    })
}

// ---------- app ----------

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    use tauri::menu::{Menu, MenuItem};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

    let open = MenuItem::with_id(app, "open", "Open Web Analytics Dev", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &quit])?;

    // Run tray-less rather than crash if the window icon failed to load.
    let icon = match app.default_window_icon() {
        Some(i) => i.clone(),
        None => return Ok(()),
    };

    TrayIconBuilder::new()
        .icon(icon)
        .menu(&menu)
        .tooltip("Web Analytics Dev")
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.show();
                    let _ = w.set_focus();
                }
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event
            {
                let app = tray.app_handle();
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.show();
                    let _ = w.set_focus();
                }
            }
        })
        .build(app)?;
    Ok(())
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir().map(|d| d.join("data")).map_err(|e| e.to_string())?;
            let store = Store::new(data_dir);
            let fresh = store.list_sites().is_empty() && store.list_monitors().is_empty();
            if fresh && !store.get_settings().demo_seeded {
                demo::seed_demo(&store);
                let _ = store.save_settings(&SettingsPatch { demo_seeded: Some(true), ..Default::default() });
            }
            let settings = store.get_settings();
            let collector = if settings.collector_enabled {
                Collector::start(store.clone(), settings.collector_port)
            } else {
                Collector::stopped()
            };
            let secrets = secrets::Secrets::new(secrets::KeyringStore);
            let _ = store_cf::migrate_remote_token_to_keyring(&store, &secrets);
            let shared = Arc::new(Mutex::new(store.clone()));
            app.manage(AppState { store: shared.clone(), collector: Mutex::new(collector), secrets });
            monitor::spawn_scheduler(app.handle().clone(), shared);
            build_tray(app.handle())?;
            // Confirm the backend is alive (also exercises the event channel).
            let _ = app.emit("backend-ready", true);
            Ok(())
        })
        .on_window_event(|win, event| {
            // Monitoring + collecting continue in the tray when the window closes.
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = win.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            sites_list,
            sites_add,
            sites_remove,
            sites_snippet,
            analytics_query,
            analytics_realtime,
            export_csv,
            funnels_list,
            funnels_add,
            funnels_remove,
            funnel_report,
            sites_snippet_remote,
            remote_sync,
            monitors_list,
            monitors_add,
            monitors_update,
            monitors_remove,
            monitors_check,
            monitors_stats,
            monitors_checks,
            incidents_list,
            settings_get,
            settings_save,
            notify_test,
            collector_status,
            demo_seed,
            data_reset,
            app_info,
            cf_accounts_list,
            cf_account_save,
            cf_account_remove,
            cf_account_rename,
            cf_account_retoken,
            cf_account_test,
            cf_zones_list,
            cf_zones_sync,
            cf_zone_import_site,
            cf_zone_import_monitor,
            cf_zones_import,
            cf_traffic
        ])
        .run(tauri::generate_context!())
        .expect("failed to run Web Analytics Dev");
}

#[cfg(test)]
mod tests {
    use super::apply_remote_token_patch;
    use crate::secrets::{MemoryStore, Secrets};
    use crate::store::SettingsPatch;

    #[test]
    fn empty_remote_token_clears_the_vault() {
        let secrets = Secrets::new(MemoryStore::default());
        let mut save = SettingsPatch { remote_token: Some("tok_save_me".to_string()), ..Default::default() };
        apply_remote_token_patch(&secrets, &mut save).unwrap();
        assert_eq!(save.remote_token, Some(String::new()), "JSON must never carry the token");
        assert!(secrets.get_remote_token().unwrap().is_some());

        let mut clear = SettingsPatch { remote_token: Some("  ".to_string()), ..Default::default() };
        apply_remote_token_patch(&secrets, &mut clear).unwrap();
        assert!(secrets.get_remote_token().unwrap().is_none(), "clearing must revoke the vault copy too");
    }

    #[test]
    fn absent_remote_token_leaves_vault_untouched() {
        let secrets = Secrets::new(MemoryStore::default());
        let mut untouched = SettingsPatch::default();
        apply_remote_token_patch(&secrets, &mut untouched).unwrap();
        assert!(untouched.remote_token.is_none());
    }
}
