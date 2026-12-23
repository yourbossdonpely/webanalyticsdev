# Roadmap — Cloudflare integration

**North star:** paste one or more Cloudflare API tokens → see every website
across all accounts in one dashboard → track or monitor any of them in one
click. Researched with five parallel design agents (API, security, backend,
UX, phasing) against the official Cloudflare docs — verdict: fully possible
with read-only tokens.

**Key facts:** `GET /zones` lists zones across all accounts a token can see
(no account id needed, `Zone Read` scope); tokens verify via
`GET /user/tokens/verify`; one token per Cloudflare user (add a second token
for a second user); REST budget 1200 req / 5 min, GraphQL 300 / 5 min; the
old REST analytics endpoint is deprecated — traffic uses GraphQL.

## Phases (each ships independently, in order)

| Phase | Issue | Goal | Depends on | Status |
|---|---|---|---|---|
| 0 — Secure token vault | [#1](https://github.com/yourbossdonpely/webanalyticsdev/issues/1) | OS-keyring token storage, verify-on-add, migrate `remote_token` | — | ✅ Done (`cloudflare-integration`) |
| 1 — Connections + zone inventory | [#2](https://github.com/yourbossdonpely/webanalyticsdev/issues/2) | Connect accounts, unified multi-account zone list | 0 | ✅ Done (`cloudflare-integration`) |
| 2 — One-click import | [#3](https://github.com/yourbossdonpely/webanalyticsdev/issues/3) | Zones → Sites + Monitors, bulk + dedupe | 1 | ✅ Done (`cloudflare-integration`) |
| 3 — Zone health | [#4](https://github.com/yourbossdonpely/webanalyticsdev/issues/4) | Status/SSL/paused badges, needs-attention filters | 1 | ✅ Done (`cloudflare-integration`) |
| 4 — Traffic snapshot | [#5](https://github.com/yourbossdonpely/webanalyticsdev/issues/5) | Read-only GraphQL traffic per zone, 24h/7d/30d | 1 | ✅ Done (`cloudflare-integration`) |

Rules carried through every phase: read-only Cloudflare calls only, tokens
never leave the OS keyring except at entry, offline-first (cached lists with
visible staleness), stub-tested protocol code, least-privilege scopes
documented in the README.

## Later / explicitly out of scope

DNS editing, cache purge, WAF rules, bot/threat analytics, alerting on
Cloudflare status changes, background tray polling — each gets its own issue
only if asked for.
