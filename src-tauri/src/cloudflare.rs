//! Web Analytics Dev by Don PELY — Cloudflare REST client + zone sync.

use crate::secrets::{SecretStore, Secrets};
use crate::store::Store;
use secrecy::{ExposeSecret, SecretString};
use serde::Deserialize;
use std::sync::Mutex;

const BASE: &str = "https://api.cloudflare.com/client/v4";
const USER_AGENT: &str = "WebAnalyticsDev-CF/0.1";
const PER_PAGE: u64 = 50;
const MAX_PAGES: u64 = 20;

#[derive(Debug, Clone)]
pub struct CfZoneData {
    pub zone_id: String,
    pub name: String,
    pub status: String,
    pub paused: bool,
    pub plan: String,
    pub name_servers: Vec<String>,
    /// Enrichment from per-zone settings fetch; None when unfetched or failed.
    pub settings: Option<CfZoneSettings>,
}

#[derive(Debug, Clone)]
pub struct CfZoneSettings {
    pub ssl_mode: String,
    pub development_mode: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CfSyncResult {
    pub imported: usize,
    pub updated: usize,
    pub removed: usize,
    /// True when the account exceeded MAX_PAGES and the listing is partial.
    /// Prune is skipped in that case so unseen rows are never deleted.
    pub truncated: bool,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CfTraffic {
    pub zone_tag: String,
    pub requests: u64,
    pub visits: u64,
    pub bytes: u64,
    pub cached_pct: f64,
}

pub const TRAFFIC_TTL_MS: i64 = 3600_000;

pub fn traffic_cache_key(zone_tag: &str, days: u32) -> String {
    format!("{zone_tag}:{days}")
}

#[derive(Debug)]
pub struct TrafficResolved {
    pub rows: Vec<CfTraffic>,
    pub stale: bool,
    pub fresh: Vec<CfTraffic>,
    pub fetch_error: Option<String>,
}

/// Pure cache/fetch orchestration: serve fresh cache, fetch the rest, fall
/// back to stale cache on fetch failure (dropping tags with no data at all).
/// `fetch` receives exactly the stale+missing tags, in input order.
pub fn resolve_traffic<F>(
    tags: &[String],
    cache: &std::collections::HashMap<String, crate::store_cf::CfTrafficCacheEntry>,
    days: u32,
    now_ms: i64,
    fetch: F,
) -> TrafficResolved
where
    F: FnOnce(&[String]) -> Result<Vec<CfTraffic>, String>,
{
    let mut fresh_map: std::collections::HashMap<String, CfTraffic> = std::collections::HashMap::new();
    let mut missing: Vec<String> = vec![];
    for t in tags {
        match cache.get(&traffic_cache_key(t, days)) {
            Some(e) if now_ms - e.fetched_at < TRAFFIC_TTL_MS => {
                fresh_map.insert(t.clone(), e.traffic.clone());
            }
            _ => missing.push(t.clone()),
        }
    }
    if missing.is_empty() {
        let rows: Vec<CfTraffic> = tags.iter().filter_map(|t| fresh_map.remove(t)).collect();
        return TrafficResolved { rows, stale: false, fresh: vec![], fetch_error: None };
    }
    match fetch(&missing) {
        Ok(fetched) => {
            for r in &fetched {
                fresh_map.insert(r.zone_tag.clone(), r.clone());
            }
            let rows: Vec<CfTraffic> = tags.iter().filter_map(|t| fresh_map.remove(t)).collect();
            TrafficResolved { rows, stale: false, fresh: fetched, fetch_error: None }
        }
        Err(e) => {
            for t in &missing {
                if let Some(e) = cache.get(&traffic_cache_key(t, days)) {
                    fresh_map.insert(t.clone(), e.traffic.clone());
                }
            }
            let rows: Vec<CfTraffic> = tags.iter().filter_map(|t| fresh_map.remove(t)).collect();
            TrafficResolved { rows, stale: true, fresh: vec![], fetch_error: Some(e) }
        }
    }
}

#[derive(Debug, Deserialize)]
struct CfApiError {
    #[serde(default)]
    code: i64,
}

#[derive(Debug, Deserialize)]
struct CfResultInfo {
    #[serde(default = "one_page")]
    total_pages: u64,
}

fn one_page() -> u64 {
    1
}

#[derive(Debug, Deserialize)]
struct CfEnvelope<T> {
    #[serde(default)]
    success: bool,
    #[serde(default)]
    errors: Vec<CfApiError>,
    result: Option<T>,
    #[serde(default)]
    result_info: Option<CfResultInfo>,
}

#[derive(Debug, Deserialize)]
struct CfVerifyResult {
    #[serde(default)]
    id: String,
}

#[derive(Debug, Deserialize, Default)]
struct CfPlanJson {
    #[serde(default)]
    name: String,
}

#[derive(Debug, Deserialize)]
struct CfZoneJson {
    id: String,
    name: String,
    #[serde(default)]
    status: String,
    #[serde(default)]
    paused: bool,
    #[serde(default)]
    plan: CfPlanJson,
    #[serde(default)]
    name_servers: Vec<String>,
}

/// Classified failure. Only the message (never the token) crosses into UI/errors.
#[derive(Debug)]
enum CfFail {
    Unauthorized(String),
    Forbidden(String),
    RateLimited(String),
    Transport(String),
    Payload(String),
}

impl CfFail {
    fn message(&self) -> String {
        match self {
            CfFail::Unauthorized(m)
            | CfFail::Forbidden(m)
            | CfFail::RateLimited(m)
            | CfFail::Transport(m)
            | CfFail::Payload(m) => m.clone(),
        }
    }
}

/// Maps an HTTP failure to a user-actionable message. Pure and token-free:
/// it only ever sees status + body, never credentials.
pub fn map_cf_error(status: u16, body: &str) -> String {
    classify(status, body).message()
}

fn classify(status: u16, body: &str) -> CfFail {
    let first_code = body
        .find("\"code\"")
        .and_then(|_| serde_json::from_str::<CfEnvelope<serde_json::Value>>(body).ok())
        .and_then(|env| env.errors.into_iter().next().map(|e| e.code));
    match status {
        401 => CfFail::Unauthorized(
            "Token rejected by Cloudflare — check the token and that it includes Zone:Read, then reconnect.".to_string(),
        ),
        403 => CfFail::Forbidden(
            if first_code == Some(10000) || body.contains("scope") || body.contains("Scope") {
                "Token lacks permission — add the Zone:Read scope to the token, then reconnect.".to_string()
            } else {
                "Cloudflare refused the request (403) — check the token's scopes and try again.".to_string()
            },
        ),
        429 => CfFail::RateLimited(
            "Cloudflare rate-limited us (429) — retry in a minute.".to_string(),
        ),
        _ => CfFail::Transport(format!("Cloudflare request failed: HTTP {status}.")),
    }
}

pub struct CfClient {
    base: String,
    client: reqwest::blocking::Client,
    token: SecretString,
}

impl CfClient {
    pub fn new(token: &SecretString) -> Result<Self, String> {
        Self::with_base(BASE, token)
    }

    pub fn with_base(base: &str, token: &SecretString) -> Result<Self, String> {
        let client = reqwest::blocking::Client::builder()
            .timeout(std::time::Duration::from_secs(15))
            .user_agent(USER_AGENT)
            .build()
            .map_err(|e| format!("Couldn't build HTTP client ({e})."))?;
        Ok(Self { base: base.trim_end_matches('/').to_string(), client, token: token.clone() })
    }

    fn get(&self, path: &str) -> Result<reqwest::blocking::Response, CfFail> {
        let url = format!("{}{}", self.base, path);
        for attempt in 0..=1 {
            let res = self
                .client
                .get(&url)
                .bearer_auth(self.token.expose_secret())
                .send()
                .map_err(|e| CfFail::Transport(format!("Couldn't reach Cloudflare — check your connection ({e}).")))?;
            if res.status().as_u16() == 429 && attempt == 0 {
                let wait = res
                    .headers()
                    .get("retry-after")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|s| s.parse::<u64>().ok())
                    .unwrap_or(2)
                    .min(30);
                std::thread::sleep(std::time::Duration::from_secs(wait));
                continue;
            }
            return Ok(res);
        }
        unreachable!("retry loop always returns");
    }

    fn get_json<T: for<'de> Deserialize<'de>>(&self, path: &str) -> Result<T, CfFail> {
        let res = self.get(path)?;
        let status = res.status().as_u16();
        let text = res.text().unwrap_or_default();
        if !(200..300).contains(&status) {
            return Err(classify(status, &text));
        }
        let env: CfEnvelope<T> = serde_json::from_str(&text)
            .map_err(|_| CfFail::Payload("Cloudflare returned data we couldn't read.".to_string()))?;
        if !env.success {
            let code = env.errors.first().map(|e| e.code).unwrap_or(0);
            let pseudo_body = format!(r#"{{"success":false,"errors":[{{"code":{code}}}]}}"#);
            return Err(classify(if code == 0 { 500 } else { 403 }, &pseudo_body));
        }
        env.result.ok_or_else(|| CfFail::Payload("Cloudflare returned an empty result.".to_string()))
    }

    /// Returns the token id on success (usable as an account label hint).
    pub fn verify(&self) -> Result<String, String> {
        self.get_json::<CfVerifyResult>("/user/tokens/verify").map(|r| r.id).map_err(|e| e.message())
    }

    /// Per-zone traffic over the last `days` days (chunked to 10 zones/call).
    /// Zones with no usable groups are excluded (per-zone degrade).
    pub fn zone_traffic(&self, zone_tags: &[String], days: u32) -> Result<Vec<CfTraffic>, String> {
        let mut all = vec![];
        for chunk in zone_tags.chunks(10) {
            all.extend(self.zone_traffic_chunk(chunk, days)?);
        }
        Ok(all)
    }

    fn zone_traffic_chunk(&self, zone_tags: &[String], days: u32) -> Result<Vec<CfTraffic>, String> {
        const QUERY: &str = "query($zoneTags:[String!],$start:Time,$end:Time){viewer{zones(filter:{zoneTag_in:$zoneTags}){zoneTag,httpRequestsAdaptiveGroups(limit:100,filter:{datetime_geq:$start,datetime_lt:$end}){count,dimensions{date},sum{edgeResponseBytes,cachedBytes},uniq{uniques}}}}}";
        let now = crate::store::now_ms();
        let start = now - (days as i64).clamp(1, 90) * 86_400_000;
        let body = serde_json::json!({
            "query": QUERY,
            "variables": {
                "zoneTags": zone_tags,
                "start": crate::analytics::iso_utc(start),
                "end": crate::analytics::iso_utc(now),
            },
        });
        let res = self
            .client
            .post(format!("{}/graphql", self.base))
            .bearer_auth(self.token.expose_secret())
            .json(&body)
            .send()
            .map_err(|e| format!("Couldn't reach Cloudflare — check your connection ({e})."))?;
        let status = res.status().as_u16();
        let text = res.text().unwrap_or_default();
        if !(200..300).contains(&status) {
            return Err(map_cf_error(status, &text));
        }
        #[derive(serde::Deserialize, Default)]
        #[serde(rename_all = "camelCase", default)]
        struct GqlSum {
            edge_response_bytes: u64,
            cached_bytes: u64,
        }
        #[derive(serde::Deserialize, Default)]
        #[serde(rename_all = "camelCase", default)]
        struct GqlUniq {
            uniques: u64,
        }
        #[derive(serde::Deserialize, Default)]
        #[serde(rename_all = "camelCase", default)]
        struct GqlGroup {
            count: u64,
            sum: GqlSum,
            uniq: GqlUniq,
        }
        #[derive(serde::Deserialize, Default)]
        #[serde(rename_all = "camelCase", default)]
        struct GqlZone {
            zone_tag: Option<String>,
            http_requests_adaptive_groups: Vec<GqlGroup>,
        }
        #[derive(serde::Deserialize, Default)]
        struct GqlViewer {
            #[serde(default)]
            zones: Vec<GqlZone>,
        }
        #[derive(serde::Deserialize, Default)]
        struct GqlData {
            #[serde(default)]
            viewer: GqlViewer,
        }
        #[derive(serde::Deserialize, Default)]
        struct GqlError {
            #[serde(default)]
            message: String,
        }
        #[derive(serde::Deserialize, Default)]
        struct GqlResponse {
            #[serde(default)]
            data: Option<GqlData>,
            #[serde(default)]
            errors: Vec<GqlError>,
        }
        let parsed: GqlResponse = serde_json::from_str(&text)
            .map_err(|_| "Cloudflare returned data we couldn't read.".to_string())?;
        if !parsed.errors.is_empty() {
            let joined = parsed.errors.iter().map(|e| e.message.as_str()).collect::<Vec<_>>().join("; ").to_lowercase();
            if joined.contains("permission") || joined.contains("authoriz") || joined.contains("auth") {
                return Err("Token lacks permission — add the Zone Analytics: Read scope to see traffic.".to_string());
            }
            let first = parsed.errors.into_iter().next().map(|e| e.message).unwrap_or_default();
            return Err(format!("Cloudflare traffic query failed: {}.", first.chars().take(160).collect::<String>()));
        }
        let zones = parsed.data.map(|d| d.viewer.zones).unwrap_or_default();
        let mut out = vec![];
        for z in zones {
            let Some(tag) = z.zone_tag else { continue };
            if z.http_requests_adaptive_groups.is_empty() {
                continue;
            }
            let requests: u64 = z.http_requests_adaptive_groups.iter().map(|g| g.count).sum();
            let visits: u64 = z.http_requests_adaptive_groups.iter().map(|g| g.uniq.uniques).sum();
            let bytes: u64 = z.http_requests_adaptive_groups.iter().map(|g| g.sum.edge_response_bytes).sum();
            let cached: u64 = z.http_requests_adaptive_groups.iter().map(|g| g.sum.cached_bytes).sum();
            let cached_pct = if bytes == 0 { 0.0 } else { (cached as f64 / bytes as f64 * 1000.0).round() / 10.0 };
            out.push(CfTraffic { zone_tag: tag, requests, visits, bytes, cached_pct });
        }
        Ok(out)
    }

    pub fn list_zones_page(&self, page: u64) -> Result<(Vec<CfZoneData>, u64), String> {
        let res = self
            .get(&format!("/zones?per_page={PER_PAGE}&page={page}"))
            .map_err(|e| e.message())?;
        let status = res.status().as_u16();
        let text = res.text().unwrap_or_default();
        if !(200..300).contains(&status) {
            return Err(map_cf_error(status, &text));
        }
        let env: CfEnvelope<Vec<CfZoneJson>> = serde_json::from_str(&text)
            .map_err(|_| "Cloudflare returned data we couldn't read.".to_string())?;
        if !env.success {
            return Err(map_cf_error(403, &text));
        }
        let zones = env
            .result
            .unwrap_or_default()
            .into_iter()
            .map(|z| CfZoneData {
                zone_id: z.id,
                name: z.name,
                status: z.status,
                paused: z.paused,
                plan: z.plan.name,
                name_servers: z.name_servers,
                settings: None,
            })
            .collect();
        let total = env.result_info.map(|i| i.total_pages).unwrap_or(1).max(1);
        Ok((zones, total))
    }

    /// Returns `(zones, truncated)` — truncated when total_pages exceeded MAX_PAGES.
    pub fn list_all_zones(&self) -> Result<(Vec<CfZoneData>, bool), String> {
        let mut all = vec![];
        let mut page = 1;
        let truncated = loop {
            let (zones, total_pages) = self.list_zones_page(page)?;
            all.extend(zones);
            if page >= total_pages.min(MAX_PAGES) {
                break total_pages > MAX_PAGES;
            }
            page += 1;
        };
        Ok((all, truncated))
    }

    /// Per-zone settings (SSL mode + development mode), fetched sequentially.
    /// Fails closed per zone: callers treat Err as "unknown", never fatal.
    pub fn zone_settings(&self, zone_id: &str) -> Result<CfZoneSettings, String> {
        #[derive(Deserialize)]
        struct SettingValue {
            #[serde(default)]
            value: serde_json::Value,
        }
        let ssl: SettingValue = self.get_json(&format!("/zones/{zone_id}/settings/ssl")).map_err(|e| e.message())?;
        let dev: SettingValue = self.get_json(&format!("/zones/{zone_id}/settings/development_mode")).map_err(|e| e.message())?;
        let ssl_mode = ssl.value.as_str().unwrap_or("").to_lowercase();
        let development_mode = dev.value.as_str().unwrap_or("off").eq_ignore_ascii_case("on");
        Ok(CfZoneSettings { ssl_mode, development_mode })
    }
}

/// Full sync for one account: fetch all pages, upsert cache, prune rows gone
/// from Cloudflare, record status. Lock discipline mirrors `run_check`:
/// the mutex is held only for the fast phases, never across HTTP.
pub fn sync_zones<S: SecretStore>(
    store: &Mutex<Store>,
    secrets: &Secrets<S>,
    account_id: &str,
) -> Result<CfSyncResult, String> {
    sync_zones_at(store, secrets, account_id, BASE)
}

pub fn sync_zones_at<S: SecretStore>(
    store: &Mutex<Store>,
    secrets: &Secrets<S>,
    account_id: &str,
    base: &str,
) -> Result<CfSyncResult, String> {
    // Phase 1 (locked, fast): account must exist.
    {
        let guard = store.lock().map_err(|e| e.to_string())?;
        if !guard.list_cf_accounts().iter().any(|a| a.id == account_id) {
            return Err("Cloudflare account not found.".to_string());
        }
    }
    // Phase 2 (unlocked): token read + all network I/O.
    let token = secrets
        .get_cf_token(account_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "No token stored for this account — reconnect it.".to_string())?;
    let client = CfClient::with_base(base, &token)?;
    let (zones, truncated) = match client.list_all_zones() {
        Ok(z) => z,
        Err(message) => {
            let guard = store.lock().map_err(|e| e.to_string())?;
            let revoked = message.contains("rejected");
            let _ = guard.update_cf_account_status(
                account_id,
                if revoked { "revoked" } else { "error" },
                Some(message.clone()),
            );
            return Err(message);
        }
    };
    // Enrich with per-zone settings (still unlocked). Any single failure
    // degrades that zone to unknown settings — never fails the sync.
    let zones: Vec<CfZoneData> = zones
        .into_iter()
        .map(|mut z| {
            z.settings = client.zone_settings(&z.zone_id).ok();
            z
        })
        .collect();
    // Phase 3 (locked, fast): upsert + prune + status. Prune runs only here,
    // i.e. only after a fully successful fetch — errors never wipe the cache.
    // A truncated fetch (over MAX_PAGES) skips prune: unseen rows are kept.
    let guard = store.lock().map_err(|e| e.to_string())?;
    let live: Vec<String> = zones.iter().map(|z| z.zone_id.clone()).collect();
    let (imported, updated) = guard.upsert_cf_zones(account_id, zones)?;
    let removed = if truncated { 0 } else { guard.prune_cf_zones(account_id, &live)? };
    let _ = guard.update_cf_account_status(account_id, "ok", None);
    let _ = guard.touch_cf_account_sync(account_id);
    Ok(CfSyncResult { imported, updated, removed, truncated })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secrets::{MemoryStore, Secrets};
    use crate::store::Store;
    use secrecy::SecretString;
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    fn test_store(tag: &str) -> Store {
        let dir = std::env::temp_dir().join(format!("wadev-cf-{tag}-{}", crate::store::now_ms()));
        let _ = fs::remove_dir_all(&dir);
        Store::new(dir)
    }

    /// Stub speaking the CF envelope. `mode` per Authorization token value.
    /// Counts requests when given a counter.
    fn stub(status: Arc<AtomicUsize>) -> String {
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let addr = server.server_addr();
        std::thread::spawn(move || {
            for req in server.incoming_requests() {
                status.fetch_add(1, Ordering::Relaxed);
                let token = req
                    .headers()
                    .iter()
                    .find(|h| h.field.equiv("Authorization"))
                    .map(|h| h.value.as_str().to_string())
                    .unwrap_or_default();
                let url = req.url().to_string();
                let (code, body, retry_after) = route(&token, &url);
                let mut res = tiny_http::Response::from_string(body).with_status_code(code);
                if let Some(ra) = retry_after {
                    res.add_header(tiny_http::Header::from_bytes("Retry-After", ra.as_bytes()).unwrap());
                }
                let _ = req.respond(res);
            }
        });
        format!("http://{addr}")
    }

    /// Routes by fake token value so one stub serves every test.
    fn route(token: &str, url: &str) -> (u16, String, Option<String>) {
        let path = url.split('?').next().unwrap_or("").to_string();
        if token == "Bearer bad" {
            return (401, r#"{"success":false,"errors":[{"code":10000,"message":"Authentication error"}],"result":null}"#.into(), None);
        }
        if token == "Bearer noscope" {
            return (403, r#"{"success":false,"errors":[{"code":10000,"message":"Insufficient scope"}],"result":null}"#.into(), None);
        }
        if token == "Bearer tok_rl_9x" {
            return (429, r#"{"success":false,"errors":[{"code":10000,"message":"Rate limited"}],"result":null}"#.into(), Some("1".into()));
        }
        if path.ends_with("/user/tokens/verify") {
            return (200, r#"{"success":true,"errors":[],"result":{"id":"tokid","status":"active"}}"#.into(), None);
        }
        if token == "Bearer nosettings" && path.contains("/settings/") {
            return (500, r#"{"success":false,"errors":[{"code":10000,"message":"boom"}],"result":null}"#.into(), None);
        }
        // "many" token: 25 pages so list_all_zones hits its MAX_PAGES cap.
        let total_pages = if token == "Bearer many" { 25 } else { 3 };
        if path.contains("/settings/ssl") {
            return (200, r#"{"success":true,"errors":[],"result":{"id":"ssl","value":"Full"}}"#.into(), None);
        }
        if path.contains("/settings/development_mode") {
            return (200, r#"{"success":true,"errors":[],"result":{"id":"development_mode","value":"off"}}"#.into(), None);
        }
        if path.ends_with("/zones") {
            let page = url
                .split('?')
                .nth(1)
                .unwrap_or("")
                .split('&')
                .find_map(|p| p.strip_prefix("page=").and_then(|v| v.parse::<u64>().ok()))
                .unwrap_or(1);
            let zones: Vec<String> = (1..=2).map(|i| {
                let n = (page - 1) * 2 + i;
                format!(r#"{{"id":"zone{n}","name":"site{n}.com","status":"active","paused":false,"plan":{{"name":"Free"}},"name_servers":["ns1.example","ns2.example"]}}"#, n = n)
            }).collect();
            let body = format!(
                r#"{{"success":true,"errors":[],"result":[{}],"result_info":{{"page":{},"per_page":50,"total_pages":{}}}}}"#,
                zones.join(","), page, total_pages
            );
            return (200, body, None);
        }
        (404, r#"{"success":false,"errors":[{"code":10000,"message":"not found"}],"result":null}"#.into(), None)
    }

    fn client_for(base: &str, token: &str) -> CfClient {
        CfClient::with_base(base, &SecretString::new(token.to_string())).unwrap()
    }

    #[test]
    fn settings_ssl_parses_modes() {
        let base = stub(Arc::new(AtomicUsize::new(0)));
        let s = client_for(&base, "good").zone_settings("zone1").expect("settings fetch");
        assert_eq!(s.ssl_mode, "full");
        assert!(!s.development_mode);
    }

    /// GraphQL stub returning a fixed body for POST /graphql.
    fn stub_gql(body: &'static str) -> String {
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let addr = server.server_addr();
        std::thread::spawn(move || {
            for req in server.incoming_requests() {
                let _ = req.respond(tiny_http::Response::from_string(body));
            }
        });
        format!("http://{addr}")
    }

    fn gql_fixture() -> &'static str {
        r#"{"data":{"viewer":{"zones":[
          {"zoneTag":"tagA","httpRequestsAdaptiveGroups":[
            {"count":100,"sum":{"edgeResponseBytes":10000,"cachedBytes":6000},"uniq":{"uniques":80}},
            {"count":50,"sum":{"edgeResponseBytes":5000,"cachedBytes":5000},"uniq":{"uniques":10}}
          ]},
          {"zoneTag":"tagB","httpRequestsAdaptiveGroups":[
            {"count":200,"sum":{"edgeResponseBytes":40000,"cachedBytes":0},"uniq":{"uniques":150}}
          ]}
        ]}}}"#
    }

    #[test]
    fn graphql_parses_traffic_groups() {
        let base = stub_gql(gql_fixture());
        let out = client_for(&base, "good")
            .zone_traffic(&["tagA".to_string(), "tagB".to_string()], 7)
            .expect("traffic parses");
        assert_eq!(out.len(), 2);
        let a = out.iter().find(|t| t.zone_tag == "tagA").unwrap();
        assert_eq!((a.requests, a.visits, a.bytes), (150, 90, 15000));
        assert_eq!(a.cached_pct, 73.3);
        let b = out.iter().find(|t| t.zone_tag == "tagB").unwrap();
        assert_eq!(b.cached_pct, 0.0);
    }

    #[test]
    fn traffic_degrades_per_zone_on_missing_fields() {
        let base = stub_gql(
            r#"{"data":{"viewer":{"zones":[
              {"zoneTag":"tagA","httpRequestsAdaptiveGroups":[]},
              {"zoneTag":"tagB"}
            ]}}}"#,
        );
        let out = client_for(&base, "good")
            .zone_traffic(&["tagA".to_string(), "tagB".to_string()], 7)
            .expect("partial data still returns");
        assert!(out.is_empty(), "zones without groups are excluded, got {out:?}");
    }

    #[test]
    fn graphql_auth_error_names_analytics_scope() {
        let base = stub_gql(r#"{"errors":[{"message":"not authorized: missing permission"}]}"#);
        let err = client_for(&base, "good")
            .zone_traffic(&["tagA".to_string()], 7)
            .expect_err("auth error fails");
        assert!(err.contains("Zone Analytics: Read"), "got: {err}");
    }

    #[test]
    fn resolve_traffic_ttl_and_stale_fallback() {
        use crate::store_cf::CfTrafficCacheEntry;
        use std::collections::HashMap;
        let now = 1_700_000_000_000i64;
        let row = |tag: &str, requests: u64| CfTraffic {
            zone_tag: tag.to_string(),
            requests,
            visits: 1,
            bytes: 1,
            cached_pct: 0.0,
        };
        let mut cache = HashMap::new();
        cache.insert("tagA:7".to_string(), CfTrafficCacheEntry { fetched_at: now - 1000, traffic: row("tagA", 10) });
        cache.insert("tagB:7".to_string(), CfTrafficCacheEntry { fetched_at: now - 2 * 3600_000, traffic: row("tagB", 20) });
        let tags = ["tagA".to_string(), "tagB".to_string(), "tagC".to_string()];

        // Fresh hit: only stale+missing are fetched.
        let calls = std::sync::Mutex::new(vec![]);
        let resolved = resolve_traffic(&tags, &cache, 7, now, |missing| {
            calls.lock().unwrap().push(missing.to_vec());
            Ok(missing.iter().map(|t| row(t, 99)).collect())
        });
        assert_eq!(calls.lock().unwrap().len(), 1);
        let fetched_tags: Vec<String> = {
            let mut v = calls.lock().unwrap()[0].clone();
            v.sort();
            v
        };
        assert_eq!(fetched_tags, vec!["tagB".to_string(), "tagC".to_string()]);
        assert!(!resolved.stale);
        assert_eq!(resolved.rows.iter().map(|r| r.zone_tag.clone()).collect::<Vec<_>>(), vec!["tagA", "tagB", "tagC"]);
        assert_eq!(resolved.rows[0].requests, 10); // cached value kept
        assert_eq!(resolved.fresh.len(), 2);

        // Fetch failure: stale cache served with stale=true; uncached tag dropped.
        let resolved = resolve_traffic(&tags, &cache, 7, now, |_| Err("boom".to_string()));
        assert!(resolved.stale);
        assert_eq!(resolved.rows.len(), 2);
        assert!(resolved.fresh.is_empty());
        assert_eq!(resolved.fetch_error.as_deref(), Some("boom"));
    }

    #[test]
    fn settings_failure_degrades_single_zone() {
        let store = std::sync::Mutex::new(test_store("nodegrade"));
        let acct = store.lock().unwrap().save_cf_account("A", "tok_x", None).unwrap();
        let secrets = Secrets::new(MemoryStore::default());
        secrets.set_cf_token(&acct.id, &SecretString::new("nosettings".to_string())).unwrap();
        let base = stub(Arc::new(AtomicUsize::new(0)));
        let out = sync_zones_at(&store, &secrets, &acct.id, &base).expect("sync succeeds despite settings failure");
        assert_eq!(out.imported, 6);
        let guard = store.lock().unwrap();
        let zone = &guard.list_cf_zones(Some(&acct.id))[0];
        assert_eq!(zone.status, "active");
        assert!(zone.ssl_mode.is_none(), "failed settings leave ssl unknown, not wrong");
        let dir = guard.dir().to_path_buf();
        drop(guard);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn verify_ok_and_unauthorized() {
        let base = stub(Arc::new(AtomicUsize::new(0)));
        let ok = client_for(&base, "good").verify().expect("valid token verifies");
        assert_eq!(ok, "tokid");
        let err = client_for(&base, "bad").verify().expect_err("bad token fails");
        assert!(err.contains("rejected"), "actionable message, got: {err}");
        assert!(!err.contains("Bearer bad"), "token must never leak into errors");
    }

    #[test]
    fn zones_paginate_three_pages_sequentially() {
        let counter = Arc::new(AtomicUsize::new(0));
        let base = stub(counter.clone());
        let (zones, truncated) = client_for(&base, "good").list_all_zones().expect("pages fetch");
        assert!(!truncated);
        assert_eq!(zones.len(), 6);
        assert_eq!(zones[0].zone_id, "zone1");
        assert_eq!(zones[5].zone_id, "zone6");
        assert_eq!(counter.load(Ordering::Relaxed), 3, "one request per page, no more");
    }

    #[test]
    fn forbidden_maps_to_scope_hint() {
        let base = stub(Arc::new(AtomicUsize::new(0)));
        let err = client_for(&base, "noscope").list_all_zones().expect_err("403 fails");
        assert!(err.contains("Zone:Read"), "must name the missing scope, got: {err}");
    }

    #[test]
    fn rate_limit_maps_cleanly() {
        let base = stub(Arc::new(AtomicUsize::new(0)));
        let err = client_for(&base, "tok_rl_9x").list_all_zones().expect_err("429 fails");
        assert!(err.contains("rate-limited"), "got: {err}");
        assert!(!err.contains("tok_rl_9x"), "token value must not leak: {err}");
    }

    #[test]
    fn sync_skips_prune_when_truncated() {
        let store = std::sync::Mutex::new(test_store("truncated"));
        let acct = store.lock().unwrap().save_cf_account("Big Co", "tok_x", None).unwrap();
        // A cached zone the truncated fetch will never return.
        store.lock().unwrap().upsert_cf_zones(&acct.id, vec![CfZoneData {
            zone_id: "zone-untouched".to_string(),
            name: "kept.example.com".to_string(),
            status: "active".to_string(),
            paused: false,
            plan: "Free".to_string(),
            name_servers: vec![],
            settings: None,
        }]).unwrap();
        let secrets = Secrets::new(MemoryStore::default());
        secrets.set_cf_token(&acct.id, &SecretString::new("many".to_string())).unwrap();
        let base = stub(Arc::new(AtomicUsize::new(0)));
        let out = sync_zones_at(&store, &secrets, &acct.id, &base).expect("truncated sync succeeds");
        assert!(out.truncated, "must report truncation");
        assert_eq!(out.removed, 0, "prune must not run on a truncated sync");
        let guard = store.lock().unwrap();
        assert!(
            guard.list_cf_zones(Some(&acct.id)).iter().any(|z| z.zone_id == "zone-untouched"),
            "unseen cached rows survive a truncated sync"
        );
        let dir = guard.dir().to_path_buf();
        drop(guard);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn sync_skips_revoked_account_others_succeed() {
        let store = std::sync::Mutex::new(test_store("revoke"));
        let (bad_id, good_id) = {
            let guard = store.lock().unwrap();
            let bad = guard.save_cf_account("Bad Co", "tok_bad", None).unwrap();
            let good = guard.save_cf_account("Good Co", "tok_good", None).unwrap();
            (bad.id, good.id)
        };
        let secrets = Secrets::new(MemoryStore::default());
        secrets.set_cf_token(&bad_id, &SecretString::new("bad".to_string())).unwrap();
        secrets.set_cf_token(&good_id, &SecretString::new("good".to_string())).unwrap();
        let base = stub(Arc::new(AtomicUsize::new(0)));

        let bad_res = sync_zones_at(&store, &secrets, &bad_id, &base);
        assert!(bad_res.is_err(), "revoked account sync must fail");
        let bad_row = store.lock().unwrap().list_cf_accounts().into_iter().find(|a| a.id == bad_id).unwrap();
        assert_eq!(bad_row.last_status, "revoked");

        let ok = sync_zones_at(&store, &secrets, &good_id, &base).expect("good account syncs");
        assert_eq!(ok.imported, 6);
        let guard = store.lock().unwrap();
        let good_row = guard.list_cf_accounts().into_iter().find(|a| a.id == good_id).unwrap();
        assert_eq!(good_row.last_status, "ok");
        assert_eq!(guard.list_cf_zones(Some(&good_id)).len(), 6);
        let dir = guard.dir().to_path_buf();
        drop(guard);
        let _ = fs::remove_dir_all(dir);
    }
}
