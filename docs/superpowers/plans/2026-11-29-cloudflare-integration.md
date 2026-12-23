# Cloudflare Integration Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Users paste Cloudflare API token(s) and manage every website across all their accounts — inventory, one-click uptime/analytics import, health, traffic — from one dashboard view.

**Architecture:** Rust does all Cloudflare I/O (`cloudflare.rs` REST+GraphQL client over existing blocking reqwest); tokens live in the OS keyring (`secrets.rs`) with metadata-only JSON; zones cache to `cf_zones.json` for offline use; a new `Cloudflare.tsx` view bridges into the existing Sites/Uptime flows via the current `add_site`/`add_monitor` functions.

**Tech Stack:** Tauri 2, Rust (reqwest blocking+rustls, keyring, secrecy, zeroize, serde), React 19 + TypeScript, tiny_http stub servers in tests.

**Spec:** GitHub issues [#1](https://github.com/yourbossdonpely/webanalyticsdev/issues/1) (vault), [#2](https://github.com/yourbossdonpely/webanalyticsdev/issues/2) (inventory), [#3](https://github.com/yourbossdonpely/webanalyticsdev/issues/3) (import), [#4](https://github.com/yourbossdonpely/webanalyticsdev/issues/4) (health), [#5](https://github.com/yourbossdonpely/webanalyticsdev/issues/5) (traffic); [ROADMAP.md](../../ROADMAP.md).

## Global Constraints

- Rust edition 2021, rust-version 1.77; Tauri 2; React 19.
- No Cloudflare token in plaintext JSON, logs, error strings, notifications, emitted events, or CSV exports — ever.
- All `api.cloudflare.com` calls happen in Rust; the webview never sees a token except the one-time paste field.
- Every network-facing behavior works offline from cache with visible staleness; sync failures never wipe caches.
- Protocol code is stub-tested with `tiny_http` (see `remote.rs` tests); watch each test fail first.
- Per task: `cargo test --manifest-path src-tauri/Cargo.toml` (0 failures, 0 warnings) and `npm run build` green before commit.
- UI matches the frosted-glass rework: Phosphor icons, `mg-card card`, `.mon` rows, modal/toast via App props, theme CSS vars (no hardcoded old-theme colors).

## Review Focus

- Revoked token mid-sync marks only its account `revoked`; other accounts still sync → test in Task 3 (`sync_skips_revoked_account_others_succeed`).
- 500+ zones paginate fully with no duplicates and no 429 storm → test in Task 3 (`zones_paginate_three_pages_sequentially`).
- Linux with no keyring daemon → clear error naming the fix, never silent plaintext → test in Task 1 (`keyring_unavailable_maps_to_actionable_error`).
- GraphQL plan-gated field absent → per-zone degrade, list still renders → test in Task 7 (`traffic_degrades_per_zone_on_missing_fields`).
- Import when a same-domain Site exists in different case → reuses it, zero duplicates → test in Task 5 (`import_reuses_existing_site_case_insensitive`).

---

## File map

- Create `src-tauri/src/secrets.rs` — `SecretStore` trait, `KeyringStore`, `#[cfg(test)] MemoryStore`, `Secrets<S>` (`set/get/delete_cf_token`, `set/get/delete_remote_token`), service `com.donpely.web-analytics-dev`, `map_secret_error` pure mapper.
- Create `src-tauri/src/store_cf.rs` — `CfAccountMeta`, `CfZone`, `impl Store` block (`list/save/remove_cf_account`, `list/upsert/prune_cf_zones`), files `cloudflare_accounts.json` + `cf_zones.json`.
- Create `src-tauri/src/cloudflare.rs` — `CfClient` (verify, zones pages, zone settings, GraphQL traffic), `map_cf_error` pure mapper, `sync_zones`.
- Modify `src-tauri/src/store.rs` — `reset_all` deletes the two new JSON docs (keyring wipe lives in the command, which owns `Secrets`).
- Modify `src-tauri/src/lib.rs` — `AppState.secrets`, 11 commands, `generate_handler!` entries.
- Modify `src-tauri/Cargo.toml` — add `keyring`, `secrecy`, `zeroize`.
- Modify `src/lib/types.ts`, `src/lib/api.ts` — CF types + typed wrappers.
- Create `src/views/Cloudflare.tsx` — accounts manager + unified zone list + import/health/traffic UI per task.
- Modify `src/App.tsx` — nav entry (Phosphor `Cloud` icon) + view render.
- Modify `README.md` (token scopes section), `CHANGELOG.md` (Unreleased entries per task).

### Task 1: secrets.rs — keyring vault + test backend

**Files:**
- Create: `src-tauri/src/secrets.rs`
- Modify: `src-tauri/Cargo.toml`, `src-tauri/src/lib.rs` (`mod secrets;` + `AppState.secrets`)
- Test: unit tests in `src-tauri/src/secrets.rs`

**Interfaces:**
- Consumes: nothing (first task).
- Produces: `Secrets<S: SecretStore>::new(store)`, `set_cf_token(&self, uid: &str, token: &SecretString) -> Result<(), String>`, `get_cf_token(&self, uid: &str) -> Result<Option<SecretString>, String>`, `delete_cf_token(&self, uid: &str) -> Result<(), String>`, same trio for remote token (`set_remote_token`, `get_remote_token`, `delete_remote_token`, entry `remote-collector`), `map_secret_error(keyring::Error) -> String`, `SecretStore` trait with `KeyringStore` + `#[cfg(test)] MemoryStore`.

- [ ] **Step 1: Write failing tests** — in `src-tauri/src/secrets.rs`, `#[cfg(test)] mod tests`: `memory_roundtrip` (set/get/delete/get→None), `memory_missing_is_none`, `overwrite_replaces`, `debug_redacts_secret` (`format!("{:?}", SecretString::new("abc".into()))` must not contain `abc`), `keyring_unavailable_maps_to_actionable_error` (`map_secret_error` on a simulated no-storage error mentions keyring/daemon).
- [ ] **Step 2: Run to verify they fail** — Run: `cargo test --manifest-path src-tauri/Cargo.toml secrets::` — Expected: FAIL, `secrets` module / `SecretString` not found.
- [ ] **Step 3: Add deps to `src-tauri/Cargo.toml`** — `keyring = "3"`, `secrecy = "0.8"`, `zeroize = "1"`.
- [ ] **Step 4: Implement `src-tauri/src/secrets.rs`** — trait + both stores + `Secrets<S>` + mapper; service name exactly `com.donpely.web-analytics-dev`; CF entries `cloudflare:{uid}`; mapper turns any keyring failure into `OS keyring unavailable (…) — install/enable your system keyring (e.g. gnome-keyring/KWallet on Linux). Tokens are never stored in plaintext.`
- [ ] **Step 5: Wire `AppState.secrets`** — in `src-tauri/src/lib.rs`: `mod secrets;`, field `secrets: Secrets<KeyringStore>`, construct in `setup` via `Secrets::new(KeyringStore)`. No commands yet.
- [ ] **Step 6: Run tests** — Run: `cargo test --manifest-path src-tauri/Cargo.toml` — Expected: all green, 0 warnings.
- [ ] **Step 7: Commit** — `git add src-tauri/src/secrets.rs src-tauri/Cargo.toml src-tauri/Cargo.lock src-tauri/src/lib.rs`, message `cf vault: OS-keyring secrets module`.

### Task 2: Account metadata + account commands + remote_token migration

**Files:**
- Create: `src-tauri/src/store_cf.rs`
- Modify: `src-tauri/src/store.rs` (`mod` include is via `lib.rs`; add the two JSON docs to `reset_all`), `src-tauri/src/lib.rs` (4 commands + handler entries)
- Test: unit tests in `src-tauri/src/store_cf.rs`

**Interfaces:**
- Consumes: Task 1 `Secrets` (for `cf_account_save/remove` token writes; `verify` stubbed here — real verify arrives in Task 3, so `cf_account_save` initially persists with `last_status: "unverified"` and `cf_account_test` returns `"not implemented"` error; Task 3 replaces both bodies).
- Produces: `CfAccountMeta { id, label, token_hint, account_id: Option<String>, added_at, last_status: String, last_error: Option<String>, last_sync_at: Option<i64>, created_at }`, `Store::list_cf_accounts/save_cf_account/remove_cf_account`, commands `cf_accounts_list() -> Vec<CfAccountMeta>`, `cf_account_save(label, token)`, `cf_account_remove(id)`, `cf_account_test(id)`.

- [ ] **Step 1: Write failing tests** — `save_lists_and_removes_account` (save → list len 1 with `token_hint` = last 4 only, no token field exists on the struct; remove → empty), `remove_missing_is_ok`, `remote_token_migrates_to_keyring_and_clears_json` (settings with legacy `remote_token` → after migration helper runs, keyring entry set + JSON field empty).
- [ ] **Step 2: Run to verify they fail** — Run: `cargo test --manifest-path src-tauri/Cargo.toml store_cf` — Expected: FAIL, module not found.
- [ ] **Step 3: Implement `src-tauri/src/store_cf.rs`** — structs + `impl Store` methods on files `cloudflare_accounts.json`; `mod store_cf;` reachable from `lib.rs` (`mod store_cf;` + `pub use` not needed; commands use full paths). Hint = last 4 chars of token.
- [ ] **Step 4: Implement the 4 commands in `src-tauri/src/lib.rs`** — `cf_account_save` validates nonempty label/token (reject empty with exact messages `Account label is required.` / `API token is required.`), writes keyring via `state.secrets`, saves metadata; `cf_account_remove` deletes keyring entry (ignore missing) + metadata row; `cf_account_test` returns `Err("Zone sync is not implemented yet.")` placeholder (replaced in Task 3).
- [ ] **Step 5: Migrate `remote_token`** — in `setup` (before `app.manage`): if settings `remote_token` nonempty, `secrets.set_remote_token` then save settings with `remote_token: ""`. Extend `reset_all` caller: `data_reset` command deletes all CF keyring entries (iterate `list_cf_accounts` + `delete_cf_token`) and the remote entry before `reset_all`; add `cloudflare_accounts.json` + `cf_zones.json` to `reset_all`'s file list.
- [ ] **Step 6: Run tests** — Run: `cargo test --manifest-path src-tauri/Cargo.toml` — Expected: all green, 0 warnings.
- [ ] **Step 7: Commit** — message `cf accounts: metadata store + commands + remote_token keyring migration`.

### Task 3: cloudflare.rs REST client + zone sync

**Files:**
- Create: `src-tauri/src/cloudflare.rs`
- Modify: `src-tauri/src/store_cf.rs` (`CfZone` + cache methods), `src-tauri/src/lib.rs` (replace `cf_account_test` body, add `cf_zones_list`, `cf_zones_sync`)
- Test: unit tests in `src-tauri/src/cloudflare.rs` (tiny_http stub), plus store cache tests in `store_cf.rs`

**Interfaces:**
- Consumes: Task 1 `Secrets::get_cf_token`, Task 2 `CfAccountMeta` + `Store::list_cf_accounts`.
- Produces: `CfClient::new(token: &SecretString) -> Result<Self, String>`, `#[cfg(test)] with_base`, `verify(&self) -> Result<String /*account label hint*/, String>`, `list_zones_page(&self, page: u64) -> Result<(Vec<CfZoneData>, u64 /*total_pages*/), String>`, `list_all_zones(&self) -> Result<Vec<CfZoneData>, String>` (per_page 50, max 20 pages), `CfZoneData { zone_id, name, status, paused, plan, name_servers: Vec<String> }`, `map_cf_error(status: u16, body: &str) -> String`, `sync_zones(store: &Store, secrets: &Secrets<KeyringStore>, account_id: &str) -> Result<CfSyncResult, String>`, `CfSyncResult { imported, updated, removed }`; `CfZone { id, account_id, zone_id, name, status, paused, plan, name_servers, ssl_mode: Option<String>, synced_at, site_id: Option<String>, monitor_id: Option<String> }`, `Store::list_cf_zones(account_filter)`, `Store::upsert_cf_zones(account_id, Vec<CfZoneData>)`, `Store::prune_cf_zones(account_id, &[String] /*live zone_ids*/)`.

- [ ] **Step 1: Write failing tests** — stub speaks `{success, errors[], result, result_info{page,per_page,total_pages}}`: `verify_ok_and_unauthorized` (200 with `result:{id}` vs 401 → message contains `rejected`), `zones_paginate_three_pages_sequentially` (stub counts requests; asserts all zones returned, requests == 3), `forbidden_maps_to_scope_hint` (403 code 10000 → contains `Zone:Read`), `rate_limit_maps_cleanly` (429 + Retry-After → contains `rate-limited`, token never in message — assert `!msg.contains("tok_")`), `sync_skips_revoked_account_others_succeed` (two accounts, one 401 stub → error recorded on its row only), `upsert_preserves_links_and_prune_needs_full_sync` (link fields survive upsert; prune only called on success path).
- [ ] **Step 2: Run to verify they fail** — Run: `cargo test --manifest-path src-tauri/Cargo.toml cloudflare::` — Expected: FAIL, module not found.
- [ ] **Step 3: Implement `src-tauri/src/cloudflare.rs`** — client (15s timeout, UA const `WebAnalyticsDev-CF/0.1`), envelope parsing, `per_page=50`, max 20 pages, one 429 retry honoring `Retry-After` capped at 30s, `sync_zones` (snapshot token locked-fast → network unlocked → upsert locked-fast, following `run_check` 3-phase discipline; prune only after a fully successful fetch of all pages).
- [ ] **Step 4: Implement cache methods + wire commands** — `CfZone` + `list/upsert/prune` in `store_cf.rs`; `cf_account_test` now really verifies (updates `last_status`/`last_error`); `cf_zones_list(site filter passthrough: Option<String> account_id)`, `cf_zones_sync(account_id)`; register all in `generate_handler!`.
- [ ] **Step 5: Run tests** — Run: `cargo test --manifest-path src-tauri/Cargo.toml` — Expected: all green, 0 warnings.
- [ ] **Step 6: Commit** — message `cf sync: REST client + zone cache + sync commands`.

### Task 4: Cloudflare UI view + accounts manager

**Files:**
- Create: `src/views/Cloudflare.tsx`
- Modify: `src/lib/types.ts`, `src/lib/api.ts`, `src/App.tsx` (nav entry + render)
- Test: `npm run build` (tsc) + manual screenshot proof (launch app, capture Cloudflare view — see Records); no JS unit harness exists for views.

**Interfaces:**
- Consumes: Task 2/3 commands via new wrappers `listCfAccounts/saveCfAccount/removeCfAccount/testCfAccount/listCfZones/syncCfZones`, types `CfAccountView { id, label, tokenHint, accountId, addedAt, lastStatus, lastError, lastSyncAt }`, `CfZoneView { id, accountId, accountLabel, zoneId, name, status, paused, plan, nameServers[], syncedAt, siteId, monitorId }`.
- Produces: `Cloudflare.tsx` default export with props `(toast, openModal, closeModal)` matching `Sites.tsx` conventions.

- [ ] **Step 1: Write the view skeleton + types + wrappers first** — types, api wrappers, `Cloudflare.tsx` rendering accounts section (label, `••••hint`, zone count, last-sync, Test/Rename/Remove) + zone list (status dot: active→up, pending→unknown, else→down; search; account filter; Sync now; per-zone Track/Monitor buttons calling existing `api.addSite`/`api.addMonitor` + toast; empty/expired/offline states per spec).
- [ ] **Step 2: Run `npm run build`** — Expected: FAIL on missing `Cloudflare` import in `App.tsx` (write the import + nav entry + render as part of this step, then re-run).
- [ ] **Step 3: Verify green + screenshot** — Run: `npm run build` — Expected: exit 0. Then launch the release binary against fixture data? No — record a real screenshot: run app, connect stub? Out of scope; instead verify render by `npm run build` + code review of props flow, and capture the view screenshot in the final task after import/health land. Ledger this deferral.
- [ ] **Step 4: Commit** — message `cf ui: Cloudflare view + accounts manager`.

### Task 5: One-click import zones → Sites + Monitors

**Files:**
- Modify: `src-tauri/src/lib.rs` (`cf_zone_import_site(zone_id)`, `cf_zone_import_monitor(zone_id)`), `src-tauri/src/store_cf.rs` (link setters), `src/views/Cloudflare.tsx` (wire buttons + badges)
- Test: unit tests in `src-tauri/src/store_cf.rs` + `lib.rs`-adjacent logic tests where possible (commands themselves stay thin; test link/dedupe helpers)

**Interfaces:**
- Consumes: Task 3 `CfZone` cache + links; existing `Store::add_site`/`add_monitor`.
- Produces: `Store::link_cf_zone_site(zone_row_id, site_id)`, `Store::link_cf_zone_monitor(zone_row_id, monitor_id)`, `Store::clear_cf_links_for_site(site_id)`, `Store::clear_cf_links_for_monitor(monitor_id)`; import dedupe rule: match existing `Site` by lowercased domain, existing `Monitor` by lowercased URL (`https://<zone>`), else create.

- [ ] **Step 1: Write failing tests** — `import_reuses_existing_site_case_insensitive` (Site `Example.COM` exists → import links it, site count stays 1), `import_reuses_existing_monitor_by_url`, `remove_monitor_clears_cf_link` (extend `remove_monitor` + `remove_site` to clear links), `bulk_import_is_idempotent` (import-all helper twice → second run creates zero).
- [ ] **Step 2: Run to verify they fail** — Run: `cargo test --manifest-path src-tauri/Cargo.toml cf_import` — Expected: FAIL, functions not found.
- [ ] **Step 3: Implement link helpers + extend `remove_site`/`remove_monitor`** — in `store_cf.rs` + `store.rs`.
- [ ] **Step 4: Implement the two commands + wire UI buttons/badges** — commands return `{ site|monitor, created: bool }`; UI shows `Tracked ✓`/`Monitored ✓` badges and bulk Track/Monitor-selected with summary toast.
- [ ] **Step 5: Run tests + build** — Run: `cargo test --manifest-path src-tauri/Cargo.toml` and `npm run build` — Expected: all green.
- [ ] **Step 6: Commit** — message `cf import: one-click zones to Sites + Monitors`.

### Task 6: Zone health (status/SSL/paused)

**Files:**
- Modify: `src-tauri/src/cloudflare.rs` (`zone_settings`), `src-tauri/src/store_cf.rs` (persist `ssl_mode`), `src/views/Cloudflare.tsx` (filters + badges), `src/views/Uptime.tsx` (CF badge on linked rows)
- Test: unit tests in `src-tauri/src/cloudflare.rs` (stub)

**Interfaces:**
- Consumes: Task 3 client + cache.
- Produces: `CfClient::zone_settings(&self, zone_id) -> Result<CfZoneSettings, String>` with `CfZoneSettings { ssl_mode: String, development_mode: bool }` (reads `GET /zones/{id}/settings/ssl` + `/settings/development_mode`, sequential); `sync_zone_details` folds into `cf_zones_sync` (details fetched per zone, failure degrades that zone only).

- [ ] **Step 1: Write failing tests** — `settings_ssl_parses_modes` (stub returns `Full` → `ssl_mode == "full"`), `settings_failure_degrades_single_zone` (settings 500 → zone keeps status fields, `ssl_mode` None, sync still succeeds), `paused_and_pending_map_to_health` (pure mapper test if extracted, else via stub).
- [ ] **Step 2: Run to verify they fail** — Run: `cargo test --manifest-path src-tauri/Cargo.toml zone_settings` — Expected: FAIL, method not found.
- [ ] **Step 3: Implement settings fetch + persist `ssl_mode` in upsert.**
- [ ] **Step 4: UI** — filter chips (All / Needs attention / Paused / Pending), health badge with reason, SSL column, CF badge on linked Uptime rows.
- [ ] **Step 5: Run tests + build** — green, 0 warnings.
- [ ] **Step 6: Commit** — message `cf health: zone status/SSL/paused badges`.

### Task 7: Traffic snapshot (GraphQL, read-only)

**Files:**
- Modify: `src-tauri/src/cloudflare.rs` (GraphQL), `src-tauri/src/store_cf.rs` (`cf_traffic_cache.json` via `Store` helpers), `src-tauri/src/lib.rs` (`cf_traffic` command), `src/views/Cloudflare.tsx` (Traffic section)
- Test: unit tests in `src-tauri/src/cloudflare.rs` (stub GraphQL)

**Interfaces:**
- Consumes: Task 3 client + cache conventions.
- Produces: `CfClient::zone_traffic(&self, zone_tags: &[String], days: u32) -> Result<Vec<CfTraffic>, String>`, `CfTraffic { zone_tag, requests: u64, visits: u64, bytes: u64, cached_pct: f64 }`, ranges `1/7/30` days mapped to GraphQL `datetime_geq: now-Nd`; command `cf_traffic(zone_ids: Vec<String>, days: u32)` with 1h per-zone+range cache; missing-scope error contains `Zone Analytics: Read`.

- [ ] **Step 1: Write failing tests** — `graphql_parses_traffic_groups` (stub envelope → correct sums), `traffic_degrades_per_zone_on_missing_fields` (zone missing from response → excluded, others kept), `graphql_auth_error_names_analytics_scope` (error body → contains `Zone Analytics: Read`), `traffic_cache_ttl` (fresh cache hit → zero HTTP calls — stub counts).
- [ ] **Step 2: Run to verify they fail** — Run: `cargo test --manifest-path src-tauri/Cargo.toml zone_traffic` — Expected: FAIL, method not found.
- [ ] **Step 3: Implement GraphQL query + parsing + 1h cache.**
- [ ] **Step 4: UI** — Traffic section: range presets (24h/7d/30d), per-zone cards (requests, visits, bandwidth, cache %), account totals row, stale-with-timestamp offline rendering.
- [ ] **Step 5: Run tests + build** — green, 0 warnings.
- [ ] **Step 6: Commit** — message `cf traffic: read-only GraphQL snapshot`.

### Task 8: Docs, changelog, final gates

**Files:**
- Modify: `README.md` (token scopes section + Cloudflare feature bullets), `CHANGELOG.md` (Unreleased → phase entries), `ROADMAP.md` (mark phases complete with commit refs)
- Test: full gates (no new unit tests; this task's test is the suite itself)

- [ ] **Step 1: Docs** — README: minimum token scopes (`Zone Read`, `Zone Settings Read`, `DNS Read`, `Zone Analytics Read` for traffic), Global-Key warning, multi-account explanation; CHANGELOG Unreleased entries; ROADMAP checkboxes.
- [ ] **Step 2: Run the full gate set** — Run: `cargo test --manifest-path src-tauri/Cargo.toml`, `cargo test --manifest-path collector-server/Cargo.toml`, `npm run test:js`, `npm run build` — Expected: all green, 0 warnings.
- [ ] **Step 3: Capture the Cloudflare view screenshot** — launch release binary with fixture-tolerant flow per Task 4 deferral; save to `docs/screenshots/cloudflare.png`; embed in README.
- [ ] **Step 4: Commit** — message `cf docs: scopes, changelog, roadmap, screenshot`.

## Self-review (author ran, 2026-11-29)

1. Spec coverage: issues #1–#5 map to Tasks 1–2, 3–4, 5, 6, 7; docs to Task 8. No gaps.
2. Step scan: each step names one checkable result; bodies appear only for algorithms (sync upsert/prune, GraphQL mapping) the signatures don't determine.
3. Type consistency: `CfZoneData` (wire) vs `CfZone` (cached row) vs `CfZoneView` (UI) named distinctly; `CfSyncResult`/`CfTraffic` shapes fixed once and reused.
4. Review Focus: all five lines carry owning-task tests (see task steps).
5. Proportion: plan states interfaces + tests, not bodies; code blocks are signatures/assertions only.

## Execution handoff

Plan saved. Human partner ordered full implementation inline ("Go ahead, implement it fully"), so execution proceeds natively in this session per superpowers:executing-plans, with a fresh-reviewer subagent for the final whole-branch review. Branch: `cloudflare-integration`.
