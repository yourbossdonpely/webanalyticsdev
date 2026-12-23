# Web Analytics Dev — frosted-glass port evidence

Date: 2026-12-23 · Port plan: [`docs/FROSTED-GLASS-PORT.md`](FROSTED-GLASS-PORT.md) ·
Normative design: `appbuildtemplate/guide/DESIGN.md` · Assets: `appbuildtemplate/assets/design-reference/muse-frosted-glass/`.

**GATE 0 status: CLOSED** — all Phase 0–3 items and all Done gates are ticked below
and in the port plan. No owner waiver was needed or given.

UI re-skin only. `src-tauri/src/`, `tracker/`, `collector-server/`, `tests/` have **0 changed lines**
(`git status --short -- tracker collector-server tests src-tauri/src` → empty). Product name,
identifier `com.donpely.web-analytics-dev`, MIT license, data format and settings keys
unchanged.

---

## 1. What changed

| Area | Change |
|---|---|
| Tokens | `src/lib/design/tokens.css` copied 1:1 from the template; `src/lib/design/app-accent.css` adds `--mg-accent-fg: oklch(0.2 0.03 88)` and restates the kept gold pair. |
| Fonts | `@fontsource-variable/inter` + `@fontsource-variable/jetbrains-mono`; single loading layer `src/lib/design/fonts.css` imported once in `src/main.tsx`; UI stack `"Inter Variable", -apple-system, BlinkMacSystemFont, "SF Pro Text", "Segoe UI", system-ui, sans-serif`; mono `"JetBrains Mono Variable", "JetBrains Mono", ui-monospace, monospace`. |
| Icons | `@phosphor-icons/react` (2.1.10) at 13–18px, replacing every emoji/glyph icon (nav, buttons, ✕, ☁, ＋, ⬇, ▲▼●, 🔴, status dots, onboarding 👋). Brand SVG kept as the brand mark; window chrome is PNG only. |
| Theme | `src/lib/theme.ts` (key `donpely.theme.mode`, modes `system \| light \| dark`), pre-paint inline script in `index.html`, `.mg-segtabs` **System \| Light \| Dark** in the pill header. Old `light` React state, `body.light` CSS and emoji toggle removed. |
| Window chrome | `tauri.conf.json`: `decorations:false`, `transparent:true`, `shadow:true`. Capability adds `core:window:allow-close`, `allow-minimize`, `allow-toggle-maximize`, `allow-start-dragging`, `allow-set-focus`. New `src/components/TrafficLights.tsx` + `src/components/Titlebar.tsx`. |
| Shell | `#app.mg-window` floating shell (inset 14px, 24px radius, clip); `body` mesh from copied tokens; flush full-height frosted sidebar (`#sidebar`); pill header `.mg-pill-header`; filter strip; `#view` scroll area; cards use `.mg-card` + app padding (18px). |
| Views | All six views re-skinned: Overview (KPIs, chart, heatmap, tables, CSV modal), Realtime, Funnels (+ report), Uptime (monitors, ticks, incidents, history), Sites (+ snippet modals), Settings (`.mg-switch` single on-colour `var(--mg-accent)`), onboarding modal, toasts. `window.confirm` flows left as-is (see §5). |
| Charts | `components/charts.tsx`: gradient/line/points = `var(--mg-accent)`, delta arrows = Phosphor CaretUp/CaretDown/Minus, heatmap = `color-mix(in oklch, var(--mg-accent) N%, transparent)`, `.bar` = accent-mix gradient (18% → 45%, reference `.mg-effort-range` pattern). |
| Portals | `#modal-root` / `#modal-card` and `#toast-root` / `.toast` mount at `document.body` via `createPortal` (frosted 18px cards over a blurred dim overlay). |
| Fallbacks | Solid-token fallback in `@supports not ((backdrop-filter: blur(1px)) or (-webkit-backdrop-filter: blur(1px)))`, `@media (prefers-reduced-transparency: reduce)` (same solid values), `@media (prefers-reduced-motion: reduce)`; `.mg-iconbtn` raised to 28px per DESIGN §8. |
| Old CSS removed | Old dark-only `:root` palette, `--accent-2`, `body.light`, flat topbar, sticky elements. |

Files: `index.html`, `src/main.tsx`, `src/App.tsx`, `src/styles.css`, `src/lib/theme.ts`,
`src/lib/design/{tokens.css,app-accent.css,fonts.css}`, `src/components/{TrafficLights,Titlebar,charts}.tsx`,
`src/views/*.tsx`, `public/traffic/*.png` (6), `src-tauri/tauri.conf.json`,
`src-tauri/capabilities/default.json`, `scripts/contrast-check.mjs`, `scripts/shoot-frosted.mjs`,
`scripts/capture-window.ps1`, `docs/PORT-EVIDENCE.md`, `docs/screenshots/frosted-glass/*`.

---

## 2. WCAG contrast (`node scripts/contrast-check.mjs` → exit 0)

Measured with WCAG 2.1 relative luminance in Node: `oklch` → sRGB, tokens alpha-composited
over sampled dark/light mesh zones (worst case kept), floors: normal text 4.5:1, large
text/UI/icons/focus 3:1. Focus ring = `--mg-accent-deep` in light, `--mg-accent` in dark.

| Pair | Light | Dark | Floor |
|---|---|---|---|
| Body text on `--mg-panel` | 12.56 | 10.03 | 4.5 |
| Text on `--mg-sidebar` | 14.38 | 10.02 | 4.5 |
| Text on `--mg-card` | 14.93 | 6.34 | 4.5 |
| Secondary on sidebar / card / panel | 6.32 / 6.56 / 5.52 | 7.75 / 4.90 / 7.75 | 4.5 |
| Muted (icon/tertiary) on card / panel | 4.50 / 3.78 | 3.81 / 6.02 | 3.0 |
| Focus ring vs card / panel | 5.92 / 4.98 | 4.93 / 7.79 | 3.0 |
| `--mg-accent-deep` text on card / sidebar | 5.92 / 5.70 | 4.93 / 7.79 | 4.5 |
| `--mg-accent-fg` on `--mg-accent` fill | 10.31 | 10.31 | 4.5 |
| `--up` text on card | 4.51 | 5.05 | 4.5 |
| `--down` text on card | 5.80 | 4.62 | 4.5 |
| `--warn` text on card | 5.26 | 4.91 | 4.5 |
| Danger button text on fill | 6.54 | 6.54 | 4.5 |
| Text on modal/toast card | 13.21 | 4.91 | 4.5 |
| Status dots (up / down) vs card | 4.51 / 5.80 | 5.05 / 4.62 | 3.0 |
| INFO data-viz accent bar / heatmap top cell vs card | 1.56 | 4.03 | — |

Accent decisions recorded after measurement:
- Gold pair kept from `tokens.css`: `--mg-accent: oklch(0.82 0.15 88)`; light `--mg-accent-deep: oklch(0.48 0.1 72)`; `--mg-accent-fg: oklch(0.2 0.03 88)`.
- Dark `--mg-accent-deep` uses the bright gold `oklch(0.88 0.13 90)` (accent **text** on dark glass; `oklch(0.84 0.14 88)` measured 4.31:1 on the worst dark card, below 4.5).
- Dark text tokens are app-defined because DESIGN §5.2 says they inherit the app foreground/muted/subtle: `--mg-text #f2f2f5`, `--mg-secondary #d6d6de`, `--mg-muted #bdbdc9`; semantic text colours dark: up `#7ff0ad`, down `#ffc2bd`, warn `#ffd166` (first picks measured 3.1–4.2 and were raised).
- `--mg-muted` is used only for icons/tertiary marks, never body copy (secondary is the small-text floor).
- Data-viz bars and heatmap are accent-mix fills prescribed by the plan; their exact numbers are in the adjacent numeric column / cell tooltip (informational ratios shown above).

---

## 3. Commands and results

| Command | Result |
|---|---|
| `npm run build` (`tsc && vite build`) | **PASS**, exit 0 — `dist/assets/index-*.css 27.14 kB`, `index-*.js 319.99 kB` (Inter + JetBrains Mono woff2 emitted). |
| `npm run test:js` (`node --test tests/tracker.test.js`) | **PASS** — 7 tests, 7 pass, 0 fail. |
| `cargo test --manifest-path src-tauri/Cargo.toml` | **PASS** — 21 passed, 0 failed (unit) + 0 doc-tests. |
| `node scripts/contrast-check.mjs` | **PASS**, exit 0 (all pairs, §2). |
| `npx tauri dev` | Dev profile built in 33.09s, `target\debug\webanalyticsdev.exe` running; real window captured → `docs/screenshots/frosted-glass/tauri-dev-window.png` (dark, follows OS, real demo data, Inter font, traffic lights top-left, pill header). |
| `npx tauri build` | **PASS**, exit 0 — release exe + `Web Analytics Dev_0.1.5_x64_en-US.msi` (5.16 MiB) + `Web Analytics Dev_0.1.5_x64-setup.exe` (3.66 MiB). Installer was **not installed** (avoid changing the machine); the installed-app smoke test is the one thing not exercised. |
| `node scripts/shoot-frosted.mjs` (Playwright 1.66, built UI on `vite preview` + `window.__TAURI_INTERNALS__` mock) | **PASS**, exit 0, 36 screenshots, no page/console errors; behaviour checks: first run follows OS dark ✓, manual Light applied ✓, `donpely.theme.mode` stored ✓, persists after reload ✓, System follows live OS dark↔light ✓, reduced-motion media applies and pulse duration 1e-06s ✓. |
| `powershell scripts/capture-window.ps1` | Captured the real `webanalyticsdev.exe` window with `PrintWindow` (no focus switch). |

---

## 4. Screenshot matrix (`docs/screenshots/frosted-glass/`, 1280×840 unless noted)

Every row exists in **light** and **dark** as `<theme>-<name>.png`:

| Matrix item (§6.3) | Files |
|---|---|
| 1. Overview, filter bar active (row clicked), hover state, windowed | `{light,dark}-overview-filtered.png` |
| 1. Overview heatmap (`Weekday × hour activity`) | `{light,dark}-overview-heatmap.png` |
| 1. Overview maximized size (1600×1000 viewport) | `{light,dark}-overview-maximized.png` |
| 2. Realtime with live feed | `{light,dark}-realtime.png` |
| 2. Realtime empty state | `{light,dark}-realtime-empty.png` |
| 3. Funnels with steps + conversion report | `{light,dark}-funnels-report.png` |
| 3. New-funnel modal (builder steps) | `{light,dark}-funnels-new-modal.png` |
| 4. Uptime: monitors up + down + paused, open + resolved incidents | `{light,dark}-uptime.png` |
| 4. Uptime history modal (tick timeline) | `{light,dark}-uptime-history-modal.png` |
| 5. Sites list | `{light,dark}-sites.png` |
| 5. Sites snippet modal | `{light,dark}-sites-snippet-modal.png` |
| 6. Settings: all rows, switches on/off, collector running | `{light,dark}-settings.png` |
| 7. Onboarding modal (first run) | `{light,dark}-onboarding-modal.png` |
| 7. Toast ok + toast error | `{light,dark}-toasts.png` |
| 8. Theme segmented control states | visible in every shot; System/Light/Dark pressed states exercised by the behaviour checks |
| 8. Traffic lights rest / group hover / unfocused | `{light,dark}-traffic-rest.png`, `-traffic-hover.png`, `-traffic-unfocused.png` (380×110 crops) |
| 9. Fallback (solid tokens, blur removed — `@supports-not` branch) | `{light,dark}-overview-fallback-solid.png` |
| Real app window (`npx tauri dev`, PrintWindow capture) | `tauri-dev-window.png` |

Audit of the shots: mesh visible around the 14px shell inset; all four shell corners round;
flush sidebar fills the shell height with the shell clip rounding its bottom-left corner;
pill header floats at 14px; 12px row gaps; cards 18px, modals 18px, pill header 16px,
controls/nav 16px or 999px pills; no square interior corners; modal overlay blur + card
unclipped at body; active nav and switch-on both use the single gold accent; crisp text on
the brightest mesh zones (light pink/lavender top-right, dark pink/blue top).

---

## 5. Notes, deviations and limits (read before judging a gate)

1. **Traffic-light placement.** The plan's §4.4 wording says "in the pill header's left
   end". This layout has a flush full-height sidebar, so the lights sit in the window's
   top-left titlebar zone at the top of the sidebar (46×48 hit areas, 14px from the shell
   top, on the pill header's top alignment line), which is what DESIGN.md §3.1/§8/§9
   explicitly allows for flush-sidebar layouts. The pill header (`.mg-pill-header`, drag
   region) spans the main column. Order is close → minimize → zoom, with real Tauri
   actions, focus dim via `onFocusChanged` + focus/blur fallback, aria-labels, PNG hover
   glyphs, CSS circle fallback colours.
2. **Mock data in the screenshot matrix.** The 36 matrix screenshots were rendered from the
   production build in headless Chromium with `window.__TAURI_INTERNALS__` mocked
   (`scripts/shoot-frosted.mjs`; payload shapes mirror `src/lib/types.ts` and the Rust
   demo seed). The real app is separately evidenced by `tauri-dev-window.png` from
   `npx tauri dev` against the real Rust backend and demo data.
3. **Tauri interactions not physically exercised.** Traffic-light clicks, window dragging,
   OS maximize and the installer install were **not** performed in this session (they
   control the user's desktop / change the machine). They are wired to
   `getCurrentWindow().close()/minimize()/toggleMaximize()`, `data-tauri-drag-region` and
   the capability permissions in §1; the packaged bundles were built but not installed.
   Focus dim was verified with the real handler (window `blur`) in the browser run and the
   Tauri `onFocusChanged` listener is registered.
4. **Erase-data / delete confirmations** keep the pre-existing native `window.confirm()`
   dialog (behaviour/copy unchanged, UI re-skin only) — there is no custom confirm modal to
   screenshot.
5. **Demo site labels contain 🟣.** The Rust demo seed names sites `🟣 Demo Shop (demo)`
   etc. (`src-tauri/src/demo.rs`). Backend and demo copy are out of scope and untouched, so
   that emoji is data, not a UI icon; no UI icon is an emoji or glyph.
6. **`prefers-reduced-transparency` on Chromium/WebView2.** Chromium does not match the
   media query yet (`matchMedia` false in the test run), so the rule is present for
   supporting engines; the solid-token fallback values are proven by
   `*-overview-fallback-solid.png` (same values, blur forced off).
7. **Maximized state** is represented by a 1600×1000 viewport screenshot rather than an OS
   maximize action (see note 3).
8. **Source type.** `src/lib/design/tokens.css` keeps the template's known duplicate
   blocks verbatim; no `--mg-*` value was edited. The only token overrides are in
   `app-accent.css` (accent pair/`--mg-accent-fg`) and the dark text/semantic values listed
   in §2, plus the required `.mg-iconbtn` 28px and `.mg-switch` checked colour (accent)
   overrides.

---

## 6. Done gates (port plan §8)

- [x] Tokens copied 1:1; gold accent pair kept + `--mg-accent-fg` defined; WCAG ratios recorded (§2); single switch-on colour (`var(--mg-accent)`); no second decorative accent or stray blue.
- [x] Frameless transparent window (`decorations:false`, `transparent:true`, `shadow:true`); one pill header titlebar with drag region; interactive children `data-tauri-drag-region="false"` (see §5 note 1 for light placement, note 3 for drag not physically dragged).
- [x] Traffic lights top-left close→minimize→zoom, 14px PNGs in 46×48 hits, hover glyphs, real focus dim, aria-labels `Close`/`Minimize`/`Zoom`, real actions wired, CSS circle fallback — shots `*-traffic-{rest,hover,unfocused}.png`, real window `tauri-dev-window.png` (clicks not exercised, note 3).
- [x] Light + dark both ship; first run follows OS; manual choice persists (`donpely.theme.mode`); pre-paint script; old `light` state/`body.light` removed — behaviour checks §3, shots in both themes.
- [x] Mesh on `body`; `.mg-window` inset positioning; radii only 24/20/18/16/999; 14/12 rhythm; no square interior corners — `grep radius src/styles.css` shows only 999/18/16/24/50%/tokens.
- [x] Inter + JetBrains Mono bundled (`@fontsource-variable/*`, woff2 in `dist`); system fallback stack; Phosphor icons; no emoji/text glyph icons in UI (note 5).
- [x] All six views re-skinned; charts tokenised; modals + toasts portaled to `body` and unclipped; switches single on-colour — matrix §4.
- [x] Solid-token fallback, reduced-motion, reduced-transparency handled (`*-overview-fallback-solid.png`, behaviour checks §3, note 6).
- [x] Screenshot matrix complete light + dark; `npm run build` passes; `npm run test:js` + `cargo test` pass; packaged build produced (installer not installed, note 3); `docs/PORT-EVIDENCE.md` complete; Rust backend/tracker/collector/tray untouched (0 changed lines).
