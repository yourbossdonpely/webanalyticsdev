<div align="center">

<img src="Analytics%20Pulse%20Icon.png" width="128" height="128" alt="Web Analytics Dev logo" />

# Web Analytics Dev

**by Don PELY**

Lightweight, cookieless web analytics plus website uptime monitoring —
one fast standalone desktop app for Windows, macOS and Linux.

[![Release](https://img.shields.io/github/v/release/yourbossdonpely/webanalyticsdev)](https://github.com/yourbossdonpely/webanalyticsdev/releases)
[![CI](https://github.com/yourbossdonpely/webanalyticsdev/actions/workflows/ci.yml/badge.svg)](https://github.com/yourbossdonpely/webanalyticsdev/actions/workflows/ci.yml)
[![License: PolyForm Noncommercial](https://img.shields.io/badge/License-PolyForm_Noncommercial-blue.svg)](LICENSE)
[![Last commit](https://img.shields.io/github/last-commit/yourbossdonpely/webanalyticsdev)](https://github.com/yourbossdonpely/webanalyticsdev/commits/main)

[![Tauri](https://img.shields.io/badge/Tauri-2-FFC131?logo=tauri&logoColor=black)](https://tauri.app/)
[![React](https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=black)](https://react.dev/)
[![TypeScript](https://img.shields.io/badge/TypeScript-5-3178C6?logo=typescript&logoColor=white)](https://www.typescriptlang.org/)
[![Rust](https://img.shields.io/badge/Rust-stable-CE412B?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-blue)](https://github.com/yourbossdonpely/webanalyticsdev/releases)
[![PRs Welcome](https://img.shields.io/badge/PRs-welcome-brightgreen.svg)](https://github.com/yourbossdonpely/webanalyticsdev/pulls)

[Download](#-download) · [Features](#-features) · [Quick start](#-quick-start) · [How it works](#-how-it-works) · [Develop](#-develop)

</div>

---

![Web Analytics Dev dashboard](docs/screenshots/frosted-glass/light-overview-filtered.png)

<sub>Frosted-glass dashboard with sample data — light and dark themes.</sub>

![Cloudflare multi-account dashboard](docs/screenshots/cloudflare.png)

<sub>Cloudflare view: every website across all connected accounts, with health and one-click import.</sub>

> **Design: macOS 27 frosted-glass** (light + dark, follows the OS by default).
> Port plan and results: [`docs/FROSTED-GLASS-PORT.md`](docs/FROSTED-GLASS-PORT.md),
> evidence in [`docs/PORT-EVIDENCE.md`](docs/PORT-EVIDENCE.md). Read
> [`AGENTS.md`](AGENTS.md) before changing UI.

## 📥 Download

Get the latest standalone installer from the
**[Releases page](https://github.com/yourbossdonpely/webanalyticsdev/releases)**:

| OS | Files |
|---|---|
| Windows | `Web-Analytics-Dev_*_x64-setup.exe` (installer), `*.msi` |
| macOS | `Web-Analytics-Dev_*.dmg` (universal: Apple Silicon + Intel) |
| Linux | `*.deb` (Debian/Ubuntu), `*.rpm` (Fedora/RHEL), `*.AppImage` |
| Source | `webanalyticsdev-<version>.zip` + `Source code (zip)` |

No admin rights, no cloud account, no Docker — just install and run.

## ✨ Features

**📊 Cookieless web analytics**

- Tiny (~4 KB) tracker snippet, no cookies, no IP storage, no cross-day identifiers
- Overview dashboard: visitors, pageviews, sessions and custom events with change vs the previous period
- Day-by-day chart, top pages, sources, channels, UTM campaigns, custom events, devices, browsers, countries
- Weekday × hour activity heatmap
- Click any row to filter the whole dashboard; custom events via `wadev("Signup")` or `class="wadev-event-Signup"`
- SPA-aware: page changes in React/Vue/etc. apps are tracked automatically

**⚡ Realtime**

- Live visitor count in the sidebar, live visitors by site, latest-hits feed

**🎯 Funnels + CSV export**

- Per-site conversion funnels with ordered page/event steps and session-based reports
- One-click CSV export (daily summary or raw events) honoring site, range, and filter

**💓 Website monitoring with desktop alerts**

- HTTP(S) checks plus ICMP ping on a schedule you set (15s – 1h per site)
- A site is DOWN after 2 consecutive failures, UP again on the first success
- Native desktop notification the moment a site goes down — and when it recovers
- 24h uptime %, latency, per-check history timeline, incident log
- Monitoring keeps running in the system tray when the window is closed

**🟧 Cloudflare integration**

- Connect one or more accounts with API tokens (stored in your OS keyring, never in files)
- Every website across all accounts in one dashboard: status, plan, SSL, paused/pending health
- One-click Track (analytics) and Monitor (uptime) per zone, with bulk import
- Read-only edge traffic snapshot per zone (requests, visits, bandwidth, cache %)

**☁️ Remote collector for public sites**

- Self-hosted `wadev-collector-server` binary: receives tracker hits 24/7, desktop app imports them with Sync
- Token-guarded export, keep-all server log, optional per-site allowlist

**🖥️ Local-first desktop app**

- Standalone native app (Tauri 2 Rust core + React UI) — small, fast, offline-friendly
- Analytics data stays on your machine as plain JSON, API tokens in your OS keyring; system-tray resident; light/dark themes

## 🚀 Quick start

1. **Install** the app from the [Releases page](https://github.com/yourbossdonpely/webanalyticsdev/releases) and open it.
   It starts with fictional demo sites so every screen is alive immediately.
2. **Track a site:** go to **Sites → Add site**, then paste the snippet it shows you just before
   `</head>` on your website:
   ```html
   <script defer src="http://127.0.0.1:3415/t.js" data-site="example.com"></script>
   ```
   Custom events: `wadev("Signup")`, or add `class="wadev-event-Signup"` to any element.
   > The tracker posts to the collector built into the app while it runs. Point it at your
   > machine's LAN address (same port) to collect from other devices on your network.
3. **Monitor a site:** go to **Uptime → Add website**, enter the URL and interval.
   You'll get a desktop notification if it goes down — try the **Send test notification**
   button in **Settings** first.
4. **Clean up:** **Settings → Erase all data** wipes the demo content and starts fresh.

## ☁️ Remote collector (track public sites)

The built-in collector only hears browsers that can reach your computer. For a live
public website, run the remote collector on a server instead:

1. **Download** `wadev-collector-server-linux-x64` (or macOS/Windows) from the
   [Releases page](https://github.com/yourbossdonpely/webanalyticsdev/releases).
2. **Run it** with a strong secret (16+ chars), ideally behind HTTPS
   (Caddy, nginx, or a Cloudflare Tunnel):
   ```sh
   WADV_TOKEN='a-long-random-secret' WADV_PORT=3416 ./wadev-collector-server-linux-x64
   ```
   Optional: `WADV_SITES="example.com,shop.example.com"` to accept only your sites,
   `WADV_DATA_DIR` to choose storage (default `./data`).
3. **Connect the app:** Settings → Remote collector → paste the server URL
   (e.g. `https://hits.example.com:3416`) and the same token → Save.
4. **Switch the snippet** on your site to the remote one (Sites → ☁ Snippet):
   ```html
   <script defer src="https://hits.example.com:3416/t.js" data-site="example.com"></script>
   ```
5. **Sync:** Settings → Sync now imports every new hit (resumable; the server
   keeps its full log, so you can always re-import).

## 🟧 Cloudflare: connect your accounts

Paste API tokens from one or more Cloudflare accounts and the app lists every
website (zone) in one dashboard — then track or monitor any of them in one click.

1. **Create a token** at dash.cloudflare.com → My Profile → API Tokens →
   Create Token, with these minimum scopes (read-only; the app never changes
   anything in Cloudflare):
   - `Zone / Zone: Read` — list your websites (required)
   - `Zone / Zone Settings: Read` — SSL mode + development-mode badges
   - `Zone / DNS: Read` — reserved for upcoming DNS views
   - `Zone / Analytics: Read` — edge traffic snapshot
   > Use an **API Token**, not the legacy Global API Key (which is full access
   > to everything). One token per Cloudflare user — add a second token for a
   > second user/account group.
2. **Connect it** in the app: Cloudflare view → Connect account → paste the
   label + token → Save + Connect (the app verifies it immediately).
3. **Sync zones**, then per zone: **Track** (creates a Site + snippet flow),
   **Monitor** (creates an uptime monitor with an immediate first check), or
   bulk-select many at once. Badges show what's linked; removing a connection
   never deletes your sites or monitors.
4. **Traffic tab** per account shows edge requests/visits/bandwidth/cache %
   for 24h/7d/30d, cached hourly and viewable offline with a stale marker.

Security: tokens live only in your OS credential store (Windows Credential
Manager, macOS Keychain, Linux Secret Service); the UI can write but never
read them back, and Erase all data wipes them too.

## 🧭 How it works

```
your site ── tracker (t.js) ──POST /e──▶ collector (127.0.0.1:3415, in-app)
                                                    │
dashboard (React) ──invoke──▶ Rust core ──▶ JSON store (app data dir)
                                    │
                                    ├──▶ uptime scheduler ──▶ HTTP + ping ──▶ incidents + desktop alerts
                                    └──▶ tray icon (monitoring continues when the window is closed)
```

- **Privacy:** the tracker sends no cookies and the collector stores no IPs or user agents —
  only the page, referrer/source, device class, browser family and a daily-rotating anonymous id.
- **Storage:** `sites.json`, `events.jsonl`, `monitors.json`, `checks.jsonl`, `incidents.json`,
  `settings.json` under the app data directory. Delete the app data dir (or use Erase all data)
  and everything is gone.
- **Time buckets** are UTC in v1.

## 🛠️ Develop

Requirements: [Node.js 20+](https://nodejs.org/), [Rust stable](https://rustup.rs/)
(Windows: MSVC Build Tools; Linux: webkit2gtk/gtk3 system packages, installed by CI).

```sh
git clone https://github.com/yourbossdonpely/webanalyticsdev.git
cd webanalyticsdev
npm install
npx tauri dev        # run with hot reload
```

| Command | What it does |
|---|---|
| `cargo test --manifest-path src-tauri/Cargo.toml` | Rust unit tests (store, analytics, collector, monitor) |
| `npm run test:js` | Tracker tests (DOM-stub harness, no browser needed) |
| `npm run build` | Type-check + production frontend build |
| `npx tauri build` | Full release bundles for your OS (exe/msi, dmg, deb/rpm) |
| `npm run icons` | Regenerate all platform icons from `Analytics Pulse Icon.png` |

### Layout

```
Analytics Pulse Icon.png   official app icon (source for all platform icons)
tracker/t.js            the cookieless tracker (embedded into the app binary)
src/                    React + TypeScript dashboard (Vite)
src-tauri/              Rust backend: store, analytics, collector, monitor, tray,
                      secrets (OS keyring), cloudflare (REST + GraphQL), store_cf
  icons/                platform icons generated from the official icon (ico, icns, png sets)
collector-server/       standalone remote collector binary (self-hosted, 24/7 ingest)
.github/workflows/      ci.yml (test+build) and release.yml (tagged multi-OS bundles)
```

## 🗺️ Roadmap

- Public share links and scheduled email digests
- Per-site timezones and local-time heatmap
- Auto-updates with signed bundles
- ~~Cloudflare integration~~ ✅ shipped in 1.0.0 — see [ROADMAP.md](ROADMAP.md)

## 📄 License

Licensed under the PolyForm Noncommercial License 1.0.0 — see [LICENSE](LICENSE) and [NOTICE](NOTICE). © 2026 Don PELY. Free to use, copy, and modify for any noncommercial purpose, keeping the copyright and attribution notices. **Selling it or any other commercial use requires a separate license — [contact Don PELY](https://github.com/yourbossdonpely) to arrange one.**

Inspired by the self-hosted analytics idea (notably
[quick-web-analytics](https://github.com/Zesty0wl/quick-web-analytics)); all code here is an
original implementation.
