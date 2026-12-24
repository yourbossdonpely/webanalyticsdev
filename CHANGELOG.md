# Changelog

All notable changes to Web Analytics Dev by Don PELY.

## [Unreleased]

### Changed

- License changed from MIT to Apache License 2.0: anyone may still copy,
  modify, and redistribute freely, but the copyright and attribution
  notices (LICENSE + NOTICE, © Don PELY) must be preserved, including in
  modified files.
- License changed from Apache-2.0 to PolyForm Noncommercial 1.0.0: free
  for any noncommercial use (copy, modify, share, name must stay), but
  selling or any commercial use now requires a separate license from
  Don PELY.

## [1.0.0] - 2026-11-29

First stable major release.

### Added

- Remote collector for public sites: self-hosted `wadev-collector-server`
  binary (per-OS builds attached to releases), token-guarded sync into the
  desktop app (Settings → Sync now), remote tracker snippets (Sites → ☁
  Snippet), site allowlist and keep-all server log.
- Cloudflare integration: connect multiple accounts via API tokens (OS-keyring
  vault), unified multi-account zone dashboard with search/filter/sync,
  one-click Track/Monitor import with bulk actions and link badges, zone
  health (status/SSL/paused/dev-mode) with Uptime badges, and a read-only
  GraphQL traffic snapshot per zone (24h/7d/30d) with hourly cache.

### Fixed

- Remote-collector token migrated from plaintext JSON to the OS keyring.

## [0.1.5] - 2026-11-29

### Added

- First-run onboarding popup: welcomes new users, explains the sample data,
  and asks for the website domain to start monitoring immediately.

### Changed

- New black-and-gold visual theme across the whole dashboard.

## [0.1.4] - 2026-11-29

### Fixed

- Unix release builds (the v0.1.3 pipeline failure): handle tiny_http's
  extra `ListenAddr` variants on macOS/Linux.

### Added

- CSV export on the Overview page: daily summary or raw events, honoring the
  selected site, range and filter (raw events capped at the newest 100k rows,
  UTF-8 with BOM for Excel).
- Funnel/conversion tracking: per-site funnels with ordered page/event steps,
  session-based conversion reports (counts, % of start, % of previous step),
  plus a sample funnel in the demo data.

## [0.1.3] - 2026-11-26

### Fixed

- Uptime checks and UI commands can no longer overwrite each other's monitor
  updates (store mutex now guards every read-modify-write; slow network I/O
  still runs unlocked)
- "Erase all data" no longer resurrects the demo sites on restart (one-time
  seed flag); collector port setting clamps to 1024–65535
- App starts tray-less instead of crashing if the window icon fails to load;
  monitor scheduler retries client setup instead of dying silently
- Collector listens on all interfaces so LAN devices can report (as documented)
  and ignores query strings when routing
- Settings form re-syncs after external changes; uptime badge also refreshes
  on a timer if a push event is ever missed

### Added

- Regression tests: collector HTTP integration, monitor status matrix +
  expected-status checks, concurrent store access, tracker DOM-stub harness
  (`npm run test:js`, now part of CI)

## [0.1.2] - 2026-11-26

### Added

- Universal macOS build: one `.dmg` runs natively on Apple Silicon and Intel Macs.

## [0.1.1] - 2026-11-26

### Changed

- Official "Analytics Pulse" app icon by Don PELY now used for all desktop
  installers (Windows, macOS, Linux), the README and the tray icon.

## [0.1.0] - 2026-11-26

First public release.

### Added

- Cookieless web analytics: ~4 KB tracker (`t.js`), local collector, overview dashboard
  (visitors, pageviews, sessions, custom events, day chart, breakdowns, heatmap, filters)
- Realtime view: live visitor count, live by site, latest-hits feed
- Website monitoring: HTTP(S) + ICMP ping checks per site, 2-fail down / 1-success up logic,
  native desktop down/recovery notifications, uptime %, check history, incident log
- Standalone desktop app (Tauri 2 + React) with system tray; monitoring continues when closed
- Light/dark themes, demo data on first run, erase/reset, JSON file storage
- Installers: Windows setup `.exe` + `.msi`, macOS `.dmg`, Linux `.deb` / `.rpm` / `.AppImage`
