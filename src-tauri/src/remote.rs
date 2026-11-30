//! Web Analytics Dev by Don PELY — remote collector sync.
//!
//! Pulls tracker hits from a self-hosted `wadev-collector-server` into the
//! local store. Paginated (`latest` cursor), resumable, and tolerant of
//! malformed rows (counted as skipped, never fatal).

use crate::store::{now_ms, EventRow, Store};
use serde::Serialize;

const PAGE_LIMIT: usize = 20_000;
const MAX_PAGES: usize = 50;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncResult {
    pub imported: usize,
    pub skipped: usize,
    pub latest: i64,
}

fn base_url(raw: &str) -> String {
    let t = raw.trim().trim_end_matches('/');
    if t.is_empty() {
        String::new()
    } else {
        t.to_string()
    }
}

/// Import one export page. Returns (imported, skipped, latest).
fn import_page(store: &Store, events: &[serde_json::Value]) -> (usize, usize, i64) {
    let mut imported = 0;
    let mut skipped = 0;
    let mut latest = 0;
    for v in events {
        match serde_json::from_value::<EventRow>(v.clone()) {
            Ok(row) => {
                // Clamp absurd timestamps (client clock skew) into a sane range.
                let mut row = row;
                if row.t <= 0 || row.t > now_ms() + 24 * 3600 * 1000 {
                    row.t = now_ms();
                }
                latest = latest.max(row.t);
                match store.record_event(row) {
                    Ok(()) => imported += 1,
                    Err(_) => skipped += 1,
                }
            }
            Err(_) => skipped += 1,
        }
    }
    (imported, skipped, latest)
}

pub fn sync_from_remote(
    store: &Store,
    client: &reqwest::blocking::Client,
    remote_url: &str,
    token: &str,
    since: i64,
) -> Result<SyncResult, String> {
    let base = base_url(remote_url);
    if base.is_empty() {
        return Err("Remote collector URL is not configured (Settings → Remote collector).".to_string());
    }
    if token.trim().is_empty() {
        return Err("Remote collector token is not configured (Settings → Remote collector).".to_string());
    }
    let mut cursor = since;
    let mut imported = 0;
    let mut skipped = 0;
    for _ in 0..MAX_PAGES {
        let url = format!("{base}/export?since={cursor}&limit={PAGE_LIMIT}");
        let res = client
            .get(&url)
            .header("Authorization", format!("Bearer {}", token.trim()))
            .send()
            .map_err(|e| format!("Sync request failed: {e}"))?;
        if res.status().as_u16() == 401 {
            return Err("Sync rejected: wrong token for that collector.".to_string());
        }
        if !res.status().is_success() {
            return Err(format!("Sync failed: HTTP {}", res.status()));
        }
        let body: serde_json::Value = res.json().map_err(|e| format!("Sync returned invalid data: {e}"))?;
        let events = body.get("events").and_then(|e| e.as_array()).cloned().unwrap_or_default();
        if events.is_empty() {
            break;
        }
        let (i, s, latest) = import_page(store, &events);
        imported += i;
        skipped += s;
        cursor = cursor.max(latest);
        if events.len() < PAGE_LIMIT {
            break;
        }
    }
    Ok(SyncResult { imported, skipped, latest: cursor })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn test_store(tag: &str) -> Store {
        let dir = std::env::temp_dir().join(format!("wadev-sync-{tag}-{}", now_ms()));
        let _ = fs::remove_dir_all(&dir);
        Store::new(dir)
    }

    /// Stub /export server speaking the real protocol (auth + since + limit).
    fn stub_server(rows: Vec<serde_json::Value>) -> String {
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let addr = server.server_addr();
        std::thread::spawn(move || {
            for req in server.incoming_requests() {
                let authed = req.headers().iter().any(|h| {
                    h.field.equiv("Authorization") && h.value.as_str() == "Bearer tok"
                });
                let url = req.url().to_string();
                let body = if !authed {
                    tiny_http::Response::from_string(r#"{"ok":false}"#).with_status_code(401)
                } else {
                    let since = url.split("since=").nth(1).and_then(|s| s.split('&').next().and_then(|v| v.parse::<i64>().ok())).unwrap_or(0);
                    let limit = url.split("limit=").nth(1).and_then(|s| s.split('&').next().and_then(|v| v.parse::<usize>().ok())).unwrap_or(100);
                    let mut out: Vec<&serde_json::Value> = rows
                        .iter()
                        .filter(|v| v.get("t").and_then(|t| t.as_i64()).unwrap_or(0) > since)
                        .collect();
                    out.sort_by_key(|v| v.get("t").and_then(|t| t.as_i64()).unwrap_or(0));
                    out.truncate(limit);
                    tiny_http::Response::from_string(serde_json::json!({ "ok": true, "events": out }).to_string())
                };
                let _ = req.respond(body);
            }
        });
        format!("http://{addr}")
    }

    fn client() -> reqwest::blocking::Client {
        reqwest::blocking::Client::builder().timeout(std::time::Duration::from_secs(5)).build().unwrap()
    }

    #[test]
    fn sync_imports_filters_and_skips_garbage() {
        let store = test_store("basic");
        let now = now_ms();
        let rows = vec![
            serde_json::json!({"site": "a.com", "t": now - 3000, "kind": "pageview", "path": "/"}),
            serde_json::json!({"site": "a.com", "t": now - 2000, "kind": "event", "name": "Signup"}),
            serde_json::json!({"bogus": true, "t": now - 1000}), // no site → skipped
        ];
        let base = stub_server(rows);
        let out = sync_from_remote(&store, &client(), &base, "tok", 0).unwrap();
        assert_eq!(out.imported, 2);
        assert_eq!(out.skipped, 1);
        assert_eq!(out.latest, now - 1000);
        assert_eq!(store.load_events(Some("a.com"), 30).len(), 2);

        // Resuming from the cursor imports nothing new.
        let out = sync_from_remote(&store, &client(), &base, "tok", out.latest).unwrap();
        assert_eq!(out.imported, 0);
        let _ = fs::remove_dir_all(store.dir());
    }

    #[test]
    fn sync_rejects_bad_token_and_missing_config() {
        let store = test_store("auth");
        let base = stub_server(vec![]);
        assert!(sync_from_remote(&store, &client(), &base, "wrong", 0).is_err());
        assert!(sync_from_remote(&store, &client(), "", "tok", 0).is_err());
        assert!(sync_from_remote(&store, &client(), &base, "", 0).is_err());
        let _ = fs::remove_dir_all(store.dir());
    }
}
