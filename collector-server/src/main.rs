//! Remote collector for Web Analytics Dev by Don PELY.
//!
//! A tiny always-on server for public sites. The tracker snippet on your
//! website posts hits here; the desktop app imports them with "Sync now".
//!
//!   GET  /t.js    tracker script (same file the desktop app embeds)
//!   POST /e       ingest a hit { site, kind, path, ... } → 202
//!   GET  /export  token-guarded log tail for the desktop app (?since=&site=&limit=)
//!   GET  /health  liveness + stored hit count
//!
//! Config (environment):
//!   WADV_TOKEN     REQUIRED — shared secret, paste the same one into the app
//!   WADV_PORT      listen port, default 3416 (binds 0.0.0.0)
//!   WADV_DATA_DIR  storage dir, default ./data (events.jsonl, keep-all log)
//!   WADV_SITES     optional comma-separated allowlist, e.g. "example.com,shop.example.com"
//!
//! Put TLS in front (Caddy/nginx/Cloudflare Tunnel) and point the snippet at
//! your https:// URL — see README "Remote collector".

#[cfg(test)]
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tiny_http::{Header, Method, Response, Server};

const TRACKER_JS: &str = include_str!("../../tracker/t.js");
const DEFAULT_LIMIT: usize = 5000;
const MAX_LIMIT: usize = 20_000;

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[derive(Debug, Clone)]
struct Config {
    port: u16,
    token: String,
    data_dir: PathBuf,
    sites: Vec<String>,
}

fn load_config() -> Result<Config, String> {
    let token = std::env::var("WADV_TOKEN").unwrap_or_default().trim().to_string();
    if token.len() < 16 {
        return Err("WADV_TOKEN must be set to a secret of at least 16 characters.".to_string());
    }
    let port = std::env::var("WADV_PORT")
        .ok()
        .and_then(|v| v.parse::<u16>().ok())
        .unwrap_or(3416);
    let data_dir = std::env::var("WADV_DATA_DIR").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("data"));
    let sites = std::env::var("WADV_SITES")
        .unwrap_or_default()
        .split(',')
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .collect();
    Ok(Config { port, token, data_dir, sites })
}

fn header(key: &str, value: &str) -> Header {
    Header::from_bytes(key.as_bytes(), value.as_bytes()).expect("valid header")
}

fn events_path(cfg: &Config) -> PathBuf {
    cfg.data_dir.join("events.jsonl")
}

fn append_event(cfg: &Config, value: &serde_json::Value) -> Result<(), String> {
    fs::create_dir_all(&cfg.data_dir).map_err(|e| e.to_string())?;
    let mut f = OpenOptions::new()
        .create(true)
        .append(true)
        .open(events_path(cfg))
        .map_err(|e| e.to_string())?;
    let mut line = serde_json::to_string(value).map_err(|e| e.to_string())?;
    line.push('\n');
    f.write_all(line.as_bytes()).map_err(|e| e.to_string())?;
    Ok(())
}

/// Read the keep-all log newest-relevant-first for export filters.
fn read_log(cfg: &Config) -> Vec<serde_json::Value> {
    let text = fs::read_to_string(events_path(cfg)).unwrap_or_default();
    text.lines().filter(|l| !l.trim().is_empty()).filter_map(|l| serde_json::from_str(l).ok()).collect()
}

fn row_time(v: &serde_json::Value) -> i64 {
    v.get("t").and_then(|t| t.as_i64()).unwrap_or(0)
}

fn row_site(v: &serde_json::Value) -> String {
    v.get("site").and_then(|s| s.as_str()).unwrap_or("").to_lowercase()
}

fn authorized(req: &tiny_http::Request, cfg: &Config) -> bool {
    // Preferred: Authorization: Bearer <token>. Fallback: ?token= for quick checks.
    for h in req.headers() {
        if h.field.equiv("Authorization") {
            let val = h.value.as_str();
            if let Some(presented) = val.strip_prefix("Bearer ") {
                return presented == cfg.token;
            }
        }
    }
    req.url().split('?').nth(1).map(|qs| {
        qs.split('&').any(|pair| {
            let mut kv = pair.splitn(2, '=');
            kv.next() == Some("token") && kv.next() == Some(cfg.token.as_str())
        })
    }).unwrap_or(false)
}

fn query_param(url: &str, key: &str) -> Option<String> {
    url.split('?').nth(1).and_then(|qs| {
        qs.split('&').find_map(|pair| {
            let mut kv = pair.splitn(2, '=');
            if kv.next() == Some(key) {
                kv.next().map(|v| v.to_string())
            } else {
                None
            }
        })
    })
}

fn handle_request(cfg: &Config, mut req: tiny_http::Request) {
    let cors = [
        header("Access-Control-Allow-Origin", "*"),
        header("Access-Control-Allow-Methods", "GET, POST, OPTIONS"),
        header("Access-Control-Allow-Headers", "Content-Type, Authorization"),
    ];
    let with_cors = |mut res: Response<std::io::Cursor<Vec<u8>>>| {
        for h in &cors {
            res.add_header(h.clone());
        }
        res
    };
    let json = |mut res: Response<std::io::Cursor<Vec<u8>>>| {
        res.add_header(header("Content-Type", "application/json"));
        with_cors(res)
    };

    let path = req.url().split('?').next().unwrap_or("/").to_string();
    let response = match (req.method(), path.as_str()) {
        (Method::Options, _) => with_cors(Response::from_string("").with_status_code(204)),
        (Method::Get, "/t.js") => {
            let mut res = with_cors(Response::from_string(TRACKER_JS));
            res.add_header(header("Content-Type", "application/javascript; charset=utf-8"));
            res.add_header(header("Cache-Control", "max-age=3600"));
            res
        }
        (Method::Get, "/health") => {
            let count = read_log(cfg).len();
            json(Response::from_string(format!(
                r#"{{"ok":true,"app":"wadev-collector-server","events":{count}}}"#
            )))
        }
        (Method::Get, "/export") => {
            if !authorized(&req, cfg) {
                json(Response::from_string(r#"{"ok":false,"error":"unauthorized"}"#).with_status_code(401))
            } else {
                let since = query_param(req.url(), "since").and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
                let site = query_param(req.url(), "site").map(|s| s.to_lowercase());
                let limit = query_param(req.url(), "limit")
                    .and_then(|v| v.parse::<usize>().ok())
                    .unwrap_or(DEFAULT_LIMIT)
                    .clamp(1, MAX_LIMIT);
                let mut rows: Vec<serde_json::Value> = read_log(cfg)
                    .into_iter()
                    .filter(|v| row_time(v) > since && site.as_deref().map(|s| row_site(v) == *s).unwrap_or(true))
                    .collect();
                rows.sort_by_key(row_time);
                rows.truncate(limit);
                let latest = rows.last().map(row_time).unwrap_or(since);
                json(Response::from_string(
                    serde_json::json!({ "ok": true, "events": rows, "latest": latest, "returned": rows.len() }).to_string(),
                ))
            }
        }
        (Method::Post, "/e") => {
            let mut body = String::new();
            let read = req.as_reader().take(64 * 1024).read_to_string(&mut body);
            match read {
                Ok(_) => match serde_json::from_str::<serde_json::Value>(&body) {
                    Ok(mut value) => {
                        let site = value.get("site").and_then(|s| s.as_str()).unwrap_or("").trim().to_lowercase();
                        if site.is_empty() {
                            json(Response::from_string(r#"{"ok":false,"error":"missing site"}"#).with_status_code(400))
                        } else if !cfg.sites.is_empty() && !cfg.sites.iter().any(|s| s == &site) {
                            json(Response::from_string(r#"{"ok":false,"error":"site not allowed"}"#).with_status_code(403))
                        } else {
                            if row_time(&value) <= 0 {
                                value["t"] = serde_json::json!(now_ms());
                            }
                            // Normalize the site so exports filter reliably.
                            value["site"] = serde_json::json!(site);
                            match append_event(cfg, &value) {
                                Ok(()) => json(Response::from_string(r#"{"ok":true}"#).with_status_code(202)),
                                Err(e) => {
                                    let msg = serde_json::to_string(&e).unwrap_or_default();
                                    json(Response::from_string(format!(r#"{{"ok":false,"error":{msg}}}"#)).with_status_code(500))
                                }
                            }
                        }
                    }
                    Err(_) => json(Response::from_string(r#"{"ok":false,"error":"invalid json"}"#).with_status_code(400)),
                },
                Err(_) => json(Response::from_string(r#"{"ok":false,"error":"read failed"}"#).with_status_code(400)),
            }
        }
        _ => json(Response::from_string(r#"{"ok":false,"error":"not found"}"#).with_status_code(404)),
    };
    let _ = req.respond(response);
}

fn run_server(cfg: Config, stop: Arc<AtomicBool>) -> Result<u16, String> {
    let server = Server::http(format!("0.0.0.0:{}", cfg.port)).map_err(|e| format!("bind failed: {e}"))?;
    let bound = match server.server_addr() {
        tiny_http::ListenAddr::IP(addr) => addr.port(),
        #[allow(unreachable_patterns)]
        _ => cfg.port,
    };
    let thread_cfg = cfg.clone();
    std::thread::Builder::new()
        .name("wadev-remote-collector".into())
        .spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                match server.recv_timeout(Duration::from_millis(500)) {
                    Ok(Some(req)) => handle_request(&thread_cfg, req),
                    Ok(None) => {}
                    Err(_) => break,
                }
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(bound)
}

#[cfg(test)]
#[derive(Debug, Serialize, Deserialize)]
struct ExportDto {
    ok: bool,
    #[serde(default)]
    events: Vec<serde_json::Value>,
    #[serde(default)]
    latest: i64,
}

fn main() {
    let cfg = match load_config() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("wadev-collector-server: {e}");
            eprintln!("  Set WADV_TOKEN (min 16 chars). Optional: WADV_PORT, WADV_DATA_DIR, WADV_SITES.");
            std::process::exit(1);
        }
    };
    if let Err(e) = fs::create_dir_all(&cfg.data_dir) {
        eprintln!("wadev-collector-server: cannot create data dir: {e}");
        std::process::exit(1);
    }
    let stop = Arc::new(AtomicBool::new(false));
    match run_server(cfg.clone(), stop) {
        Ok(port) => {
            println!("wadev-collector-server listening on 0.0.0.0:{port} (data: {})", cfg.data_dir.display());
            if cfg.sites.is_empty() {
                println!("accepting hits for any site (set WADV_SITES to restrict)");
            } else {
                println!("site allowlist: {}", cfg.sites.join(", "));
            }
            loop {
                std::thread::sleep(Duration::from_secs(3600));
            }
        }
        Err(e) => {
            eprintln!("wadev-collector-server: {e}");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn test_config(tag: &str) -> Config {
        let dir = std::env::temp_dir().join(format!("wadev-remote-{tag}-{}", now_ms()));
        let _ = fs::remove_dir_all(&dir);
        Config { port: 0, token: "test-token-0123456789".to_string(), data_dir: dir, sites: vec![] }
    }

    fn client() -> reqwest::blocking::Client {
        reqwest::blocking::Client::builder().timeout(Duration::from_secs(5)).build().unwrap()
    }

    fn start(cfg: &Config) -> (String, Arc<AtomicBool>) {
        let stop = Arc::new(AtomicBool::new(false));
        let port = run_server(cfg.clone(), stop.clone()).expect("bind");
        assert_ne!(port, 0);
        (format!("http://127.0.0.1:{port}"), stop)
    }

    #[test]
    fn health_tracker_and_ingest_roundtrip() {
        let cfg = test_config("basic");
        let (base, stop) = start(&cfg);
        let http = client();

        let health = http.get(format!("{base}/health")).send().unwrap();
        assert_eq!(health.status().as_u16(), 200);

        let js = http.get(format!("{base}/t.js")).send().unwrap();
        assert_eq!(js.status().as_u16(), 200);
        assert!(js.text().unwrap().contains("wadev"));

        let res = http.post(format!("{base}/e")).body(r#"{"site":"Example.COM","kind":"pageview","path":"/"}"#).send().unwrap();
        assert_eq!(res.status().as_u16(), 202);
        assert_eq!(read_log(&cfg).len(), 1);
        assert_eq!(row_site(&read_log(&cfg)[0]), "example.com"); // normalized

        let res = http.post(format!("{base}/e")).body("{}").send().unwrap();
        assert_eq!(res.status().as_u16(), 400);
        let res = http.post(format!("{base}/e")).body("nope").send().unwrap();
        assert_eq!(res.status().as_u16(), 400);

        stop.store(true, Ordering::Relaxed);
        let _ = fs::remove_dir_all(&cfg.data_dir);
    }

    #[test]
    fn export_requires_token_and_filters() {
        let cfg = test_config("export");
        let (base, stop) = start(&cfg);
        let http = client();
        for (site, t) in [("a.com", 1000), ("a.com", 2000), ("b.com", 3000)] {
            let res = http
                .post(format!("{base}/e"))
                .body(format!(r#"{{"site":"{site}","t":{t},"path":"/"}}"#))
                .send()
                .unwrap();
            assert_eq!(res.status().as_u16(), 202);
        }

        let res = http.get(format!("{base}/export")).send().unwrap();
        assert_eq!(res.status().as_u16(), 401);

        let dto: ExportDto = http
            .get(format!("{base}/export"))
            .header("Authorization", "Bearer test-token-0123456789")
            .send()
            .unwrap()
            .json()
            .unwrap();
        assert!(dto.ok);
        assert_eq!(dto.events.len(), 3);
        assert_eq!(dto.latest, 3000);

        // since= filters, site= filters, limit= caps.
        let dto: ExportDto = http
            .get(format!("{base}/export?since=1500"))
            .header("Authorization", "Bearer test-token-0123456789")
            .send()
            .unwrap()
            .json()
            .unwrap();
        assert_eq!(dto.events.len(), 2);

        let dto: ExportDto = http
            .get(format!("{base}/export?site=b.com"))
            .header("Authorization", "Bearer test-token-0123456789")
            .send()
            .unwrap()
            .json()
            .unwrap();
        assert_eq!(dto.events.len(), 1);

        let dto: ExportDto = http
            .get(format!("{base}/export?limit=1"))
            .header("Authorization", "Bearer test-token-0123456789")
            .send()
            .unwrap()
            .json()
            .unwrap();
        assert_eq!(dto.events.len(), 1);
        assert_eq!(dto.latest, 1000); // oldest-first ordering

        stop.store(true, Ordering::Relaxed);
        let _ = fs::remove_dir_all(&cfg.data_dir);
    }

    #[test]
    fn site_allowlist_blocks_strangers() {
        let mut cfg = test_config("allow");
        cfg.sites = vec!["a.com".to_string()];
        let (base, stop) = start(&cfg);
        let http = client();
        let res = http.post(format!("{base}/e")).body(r#"{"site":"evil.com","path":"/"}"#).send().unwrap();
        assert_eq!(res.status().as_u16(), 403);
        let res = http.post(format!("{base}/e")).body(r#"{"site":"a.com","path":"/"}"#).send().unwrap();
        assert_eq!(res.status().as_u16(), 202);
        stop.store(true, Ordering::Relaxed);
        let _ = fs::remove_dir_all(&cfg.data_dir);
    }

    #[test]
    fn config_requires_strong_token() {
        std::env::set_var("WADV_TOKEN", "short");
        assert!(load_config().is_err());
        std::env::set_var("WADV_TOKEN", "long-enough-test-token-123");
        std::env::set_var("WADV_PORT", "3999");
        std::env::set_var("WADV_SITES", "a.com, b.com");
        let cfg = load_config().unwrap();
        assert_eq!(cfg.port, 3999);
        assert_eq!(cfg.sites, vec!["a.com".to_string(), "b.com".to_string()]);
        std::env::remove_var("WADV_TOKEN");
        std::env::remove_var("WADV_PORT");
        std::env::remove_var("WADV_SITES");
    }
}
