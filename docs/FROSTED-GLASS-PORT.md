# Web Analytics Dev — port to the frosted-glass design

> **Status: PORTED — GATE 0 CLOSED (2026-12-23).** The UI is on the
> frosted-glass design (light + dark). Evidence, measured WCAG ratios,
> screenshots and the ticked Done gates live in [`PORT-EVIDENCE.md`](PORT-EVIDENCE.md).
> This document stays as the locked brief and record; the old screenshot
> (`docs/screenshots/dashboard.png`) is the pre-port UI.

## 0. GATE 0 — Design-first gate (blocking)

**This port is the first task in this repo. Nothing else starts first.**

- **Blocking rule:** no new feature, bug fix, refactor, change outside this
  design system, release, or roadmap item may begin until every item in this
  document's **Done gates** is ticked with evidence in `docs/PORT-EVIDENCE.md`.
- **Order of work:** Phase 0 → Phase 1 → Phase 2 → Phase 3 → verification →
  all Done gates green → gate closed → only then new features.
- **No feature creep:** do not add new features, settings, screens, or
  behaviour changes while porting. The port is a UI re-skin only.
- **Requests during the gate:** if the owner asks for new work, tell the owner
  the design-first gate is open, finish the port first, then do the request.
- **Branch rule:** land the port on its own branch/commits. Feature branches
  start from the ported UI.
- **Waiver:** only the owner can waive the gate; quote the waiver in
  `docs/PORT-EVIDENCE.md`.
- **Gate status: CLOSED 2026-12-23** — every Phase 0–3 item and Done gate is
  ticked with evidence in `docs/PORT-EVIDENCE.md`. No waiver was used.

## 1. What we are doing

Re-skin Web Analytics Dev's UI to Don PELY's **macOS 27 frosted-glass** design
(master template: `C:\dev\appbuilddev\appbuildtemplate`, normative guide
`guide\DESIGN.md`). Identical on Windows, macOS and Linux: floating frosted
shell over a pastel mesh, custom titlebar with macOS traffic lights top-left,
pill header, light + dark themes, Inter + JetBrains Mono, Phosphor icons.

**In scope:** visual design system, window chrome, themes, fonts, icons.
**Out of scope (do not touch):** features, copy meaning, layout structure
(same sidebar + six views + topbar controls), Rust backend (`src-tauri/src/`),
tracker, collector-server, tray, notifications, product name, identifier
(`com.donpely.web-analytics-dev`), license (MIT), data files/settings keys.

## 2. Current state (measured — do not re-invent)

| Area | Today |
|---|---|
| Stack | Tauri 2 + Rust + **React 19 + TypeScript + Vite** (`npm run dev | build | tauri`). Deps include `@tauri-apps/api ^2`, `@tauri-apps/plugin-notification ^2`, React 19. |
| Window | `src-tauri/tauri.conf.json`: one window (`label: "main"`, `title: "Web Analytics Dev"`, 1280×840, min 960×620) — **native OS decorations**. Capability `default.json`: `core:default`, `notification:default` only. |
| UI files | `src/App.tsx` (323 lines), `src/styles.css` (250 lines), `src/main.tsx`, `src/views/{Overview,Realtime,Funnels,Uptime,Sites,Settings}.tsx`, `src/components/charts.tsx`, `src/lib/`. |
| Theme | **Dark by default** (no persisted choice, no OS follow): `:root` dark values (`--bg:#0b0a08`, `--accent:#e3b341`, `--accent-2:#8a6a1f`); `body.light` class toggled by a `light` React state via an emoji button (`🌞`/`🌙`). Reload resets to dark. |
| Layout | `#app` flex → `#sidebar` (240px: brand SVG mark, `#nav` buttons with emoji icons, live pill, version foot) + `#main` → sticky flat `#topbar` (site select, range select, "＋ Install tracker", theme toggle) → optional `#filter-bar` → `#view` → `#modal-root`/`#modal-card` (inside `#app`) + `#toast-root`. |
| Views | `overview` (KPIs, day chart, heatmap, tables), `realtime` (live count, hits feed), `funnels`, `uptime` (monitors, ticks, incidents), `sites` (sites + snippet), `settings` (collector, notifications, erase all data), plus onboarding modal shown on first run. |
| Icons | Emoji in nav (`📊 ⚡ 🎯 💓 🌐 ⚙️`) and buttons (`＋`, `🌞`, `🌙`, `✕`, `☁`); inline brand SVG (gold wave on dark tile); charts are inline SVG in `components/charts.tsx`. |

## 3. Copy sources (exact paths, copy verbatim)

| What | From | To |
|---|---|---|
| Tokens | `C:\dev\appbuilddev\appbuildtemplate\assets\design-reference\muse-frosted-glass\tokens.css` | `src/lib/design/tokens.css` (1:1) |
| Traffic PNGs | `...\muse-frosted-glass\traffic\{close,minimize,maximize}{,-hover}.png` | `public/traffic/` (same 6 names) |
| Theme logic | `appbuildtemplate\scaffold\src\lib\theme.ts` | `src/lib/theme.ts` (key `donpely.theme.mode`) |

Read `guide\DESIGN.md` §3, §4, §5, §6, §7, §8, §9, §10, §11, §13 before coding.

## 4. Locked design decisions for Web Analytics Dev

### 4.1 Accent (gold — already the template default)
- The template's copied gold tokens match this app's brand; **keep them**:
  `--mg-accent: oklch(0.82 0.15 88)` (bright gold, fills/flashes) and
  `--mg-accent-deep: oklch(0.48 0.1 72)` (deep gold text on light glass).
- Create `src/lib/design/app-accent.css` (loaded after `tokens.css`, before
  `styles.css`) that defines the app-level token not in copied `tokens.css`:
  `--mg-accent-fg: oklch(0.2 0.03 88)` (near-black text on gold fills).
  You may restate the gold pair there for clarity, but the values must stay
  identical to `tokens.css`.
- Remove `--accent-2` (#8a6a1f) as a separate colour: gradients (e.g. `.bar`)
  become accent mixes per the reference (`.mg-effort-range` pattern:
  `color-mix(in oklch, var(--mg-accent) 18%, transparent)` →
  `color-mix(in oklch, var(--mg-accent) 45%, transparent)`).
- Semantic colours stay semantic only: up/success green, down/danger red,
  warn amber (`--up`, `--down`, `--warn` → token-based variables). No other
  decorative accent; no stray browser blue.
- **Switch-on colour:** exactly one — `var(--mg-accent)` for every switch,
  checkbox and toggle in Settings (and any `.mg-switch`).
- **Still measure** (§6.2): changing surfaces/mesh requires re-recording WCAG
  ratios against the actual frosted surfaces.

### 4.2 Fonts and icons
- Add to `package.json` dependencies:
  `@fontsource-variable/inter` (`^5.3.0`),
  `@fontsource-variable/jetbrains-mono` (`^5.3.0`),
  `@phosphor-icons/react` (`^2.1.10`). Update the lockfile with npm.
- Create `src/lib/design/fonts.css`:
  `@import "@fontsource-variable/inter/wght.css";`
  `@import "@fontsource-variable/jetbrains-mono/wght.css";`
  Import once in `src/main.tsx`.
- UI stack: `"Inter Variable", -apple-system, BlinkMacSystemFont, "SF Pro Text", "Segoe UI", system-ui, sans-serif`;
  mono (snippet code, URLs, numbers/code chips):
  `"JetBrains Mono Variable", "JetBrains Mono", ui-monospace, monospace`.
- Icons: **Phosphor** (`@phosphor-icons/react`) at 13–16px in 28–32px hit
  areas. Replace nav emoji and button glyphs (`＋`, `🌞`, `🌙`, `✕`, `☁`) with
  Phosphor icons (keep text labels); theme control uses the segmented control
  below. Keep the brand SVG mark in the sidebar as the brand mark; window
  chrome stays traffic PNGs only.

### 4.3 Theme (light + dark, switchable)
- Light is the hero; dark uses copied tinted-glass token values (not flat black).
- Modes `system | light | dark`; storage key **`donpely.theme.mode`**; logic
  from `scaffold/src/lib/theme.ts`:
  - first run (no stored key): follow OS `prefers-color-scheme`;
  - manual choice persists across restart and overrides the OS until changed;
  - `system` follows the OS live.
- Apply `document.documentElement.dataset.theme` before first paint via inline
  script in `index.html` `<head>`.
- **Remove** the `light` React state, the `useEffect` that toggles
  `body.classList("light")`, the emoji theme button, and the `body.light` CSS
  block. Add a `.mg-segtabs` **System | Light | Dark** control in the pill
  header right side (and optionally a mirror in Settings).
- All app surfaces map to `--mg-*` tokens; no hard-coded colours in app CSS
  except semantic states and data-viz series.

### 4.4 Window chrome
- `src-tauri/tauri.conf.json` → `app.windows[0]`: add
  `"decorations": false`, `"transparent": true`, `"shadow": true`.
  Keep `label`, `title`, sizes, `resizable`, and the bundle config.
- `src-tauri/capabilities/default.json` → add:
  `"core:window:allow-close"`, `"core:window:allow-minimize"`,
  `"core:window:allow-toggle-maximize"`, `"core:window:allow-start-dragging"`,
  `"core:window:allow-set-focus"`. Keep `core:default`, `notification:default`.
- Create `src/components/TrafficLights.tsx` and `src/components/Titlebar.tsx`:
  - Normative structure (`DESIGN.md` §3): `.mg-traffic-group` (role="group"
    aria-label="Window controls") > three `.mg-traffic-btn` buttons with
    modifiers `--close`, `--minimize`, `--zoom`; each carries its CSS circle
    colour (`#FF5F57` / `#FEBC2E` / `#28C840` families) as `background`,
    **46×48px hit area**, containing the 14px PNG `<img>` plus hover PNG
    (`.mg-traffic-hover` fades in on group hover, `100ms`).
  - Order left → right: **close, minimize, zoom**; placed **top-left** in the
    pill header's left end.
  - Actions via `getCurrentWindow()`: `close()`, `minimize()`,
    `toggleMaximize()`. Browser dev (plain `vite`, no Tauri) no-ops safely.
  - Focus dim: `getCurrentWindow().onFocusChanged` toggles `.is-unfocused`
    (~50% opacity) on the group.
  - Accessible names `Close`, `Minimize`, `Zoom`; visible focus ring.
  - Pill header = `.mg-pill-header` with `data-tauri-drag-region`; all
    interactive children get `data-tauri-drag-region="false"`.

### 4.5 Layout mapping (keep structure, re-skin)
- `body` = mesh desktop (copy both mesh blocks from `tokens.css` verbatim,
  `background-attachment: fixed`).
- `#root`/`#app` → **`.mg-window`** shell (inset 14px, 24px radius,
  `overflow: hidden`; never `height:100%` + margins).
- `#sidebar` becomes the **flush full-height sidebar** inside the shell
  (`--mg-sidebar`, panel blur, hairline divider, inset top highlight): brand
  mark + name, `#nav` buttons (Phosphor icon + label, active state tokenised),
  live pill, version foot. Keep nav behaviour (`data-view`, active state).
- Main column under the pill header with the 12px gap:
  - `#topbar` content → **`.mg-pill-header`**: traffic lights far left, brand
    title, then right side: site picker select, date-range select,
    "Install tracker" button (Phosphor icon; primary/ghost token style),
    **theme `.mg-segtabs`**. On narrow widths the row may wrap without losing
    any control.
  - `#filter-bar` → frosted notice strip (`.mg-pill`/`.mg-card`), not a flat bar.
  - `#view`: `.view-title`, `.grid.kpis` / `.card` → **`.mg-card`** (18px
    radius); tables (`table.rows`), bars (`.bar` from accent mix), uptime
    monitor rows (`.mon`), status dots (semantic), uptime ticks (`.tick`),
    incident cards, form rows, switch rows, realtime `.feed-item`, heatmap
    cells (accent scale via `color-mix`). Charts in `components/charts.tsx`:
    keep geometry, re-colour grid to `--mg-border`, axis/labels to
    `--mg-secondary`/`--mg-muted`, series to accent/semantic tokens.
  - **Modals:** `#modal-root` / `#modal-card` must be rendered at
    `document.body` via `createPortal` (currently inside `#app`) so the
    shell's `overflow: hidden`/backdrop-filter cannot clip them;
    `#modal-card` → `.mg-card`/`.mg-pop` (18px radius, frosted, shadow),
    dim overlay over the mesh with scroll inside for long content. Keep all
    modal flows (onboarding, add site, add monitor, snippet, erase data).
  - **Toasts:** `#toast-root` / `.toast` → `.mg-pop` at `body` (18px radius,
    frosted), error variant keeps semantic red indicator.
  - Inputs/selects/buttons tokenised; focus rings `var(--mg-accent)`; selection
    flash `color-mix(in oklch, var(--mg-accent) 38%, transparent)`;
    scrollbars tokenised.
  - Keep `#view` scroll behaviour and all data fetching/listeners untouched.

## 5. Implementation list (work top to bottom; tick each with evidence)

### Phase 0 — Foundation
- [x] **P0.1** Copy `tokens.css` → `src/lib/design/tokens.css` (1:1).
- [x] **P0.2** Copy 6 traffic PNGs → `public/traffic/`.
- [x] **P0.3** Add font + Phosphor deps; create `src/lib/design/fonts.css`; import in `src/main.tsx`.
- [x] **P0.4** Create `src/lib/design/app-accent.css` (gold pair + `--mg-accent-fg`); run contrast script and record ratios.
- [x] **P0.5** Create `src/lib/theme.ts`; add pre-paint inline theme script to `index.html`.
- [x] **P0.6** Update `src-tauri/tauri.conf.json` (frameless/transparent/shadow) and `capabilities/default.json` (window permissions).

### Phase 1 — Shell & titlebar
- [x] **P1.1** `.mg-window` shell + body mesh; remove old dark-only `:root` and `body.light` blocks.
- [x] **P1.2** Build `TrafficLights.tsx` + `Titlebar.tsx` pill header with drag region, focus dim, theme segmented control; remove old emoji theme button and `light` state.
- [x] **P1.3** Wire theme to `dataset.theme` + persistence; verify no flash and no state loss.
- [x] **P1.4** Restyle `#sidebar` as flush sidebar + `#nav` with Phosphor icons and tokenised active/hover states.

### Phase 2 — Screen re-skin
- [x] **P2.1** Shell/topbar: site picker, range select, Install tracker, filter bar, view container.
- [x] **P2.2** Overview: KPI cards, day chart, heatmap, top pages/sources/channels/UTM/events/devices/browsers/countries tables, click-to-filter.
- [x] **P2.3** Realtime: live count, latest-hits feed, empty state.
- [x] **P2.4** Funnels: funnel builder, steps, conversion bars/cards.
- [x] **P2.5** Uptime: monitors list, status dots, uptime %, tick timeline, latency, incident log, add-monitor flow.
- [x] **P2.6** Sites: site list, snippet card/code block, add site, remote-collector snippet.
- [x] **P2.7** Settings: collector URL/token, sync, notifications test, erase data; all switches use `.mg-switch` with the single on-colour.
- [x] **P2.8** Modals (onboarding + all dialogs) portaled to `body`, frosted, unclipped; toasts portaled/frosted.

### Phase 3 — Fallbacks & a11y
- [x] **P3.1** Solid-token fallback under `@supports not ((backdrop-filter: blur(1px)) or (-webkit-backdrop-filter: blur(1px)))`.
- [x] **P3.2** `prefers-reduced-motion` and `prefers-reduced-transparency` respected.
- [x] **P3.3** Focus rings (≥1.5px accent), selection flash, contrast pass over brightest mesh areas; semantic up/down/warn where they carry text pass WCAG.
- [x] **P3.4** Corner audit: all four shell corners round; sidebar flush; cards 18px; modals 18px; no square interior junctions; portaled overlays unclipped.

## 6. Verification (evidence required)

### 6.1 Commands (from repo root)
- `npm run build` — `tsc && vite build` must pass.
- `npx tauri dev` — desktop window: traffic lights work, drag, hover glyphs,
  focus dim, PNGs load (no 404s).
- `npx tauri build` — packaged installer smoke test; verify chrome, fonts,
  theme persistence across restart.
- Regression: `node --test tests/tracker.test.js` and
  `cargo test --manifest-path src-tauri/Cargo.toml` still pass.
- Record commands + outputs + screenshot paths in `docs/PORT-EVIDENCE.md`.

### 6.2 WCAG contrast script
Add a dev-only script (e.g. `scripts/contrast-check.mjs`, not bundled) that
computes WCAG 2.1 ratios for the gold accent pair and text tokens against
actual surfaces over the brightest mesh stop:
- floors: normal text ≥ 4.5:1, large text/UI/focus ≥ 3:1;
- accent text on `--mg-card`, `--mg-panel`, `--mg-sidebar`; `--mg-accent-fg`
  on `--mg-accent`; focus ring vs panel/card; semantic up/down/warn where they
  carry text.
- Record measured ratios in `docs/PORT-EVIDENCE.md`.

### 6.3 Screenshot matrix (each in light AND dark)
1. Overview — with demo data, filter bar active, hover/filtered state — windowed + maximized.
2. Realtime — live feed with hits; empty state.
3. Funnels — with steps + results.
4. Uptime — monitors (up + down status), incidents, empty state.
5. Sites — list + snippet modal/section.
6. Settings — all rows, switches on/off, collector section.
7. Onboarding modal open (first run); erase-data confirm modal; toast ok/error.
8. Theme segmented control states; traffic lights rest / group-hover / unfocused.
9. `backdrop-filter`-off build (forced fallback branch).

Audit every shot: mesh visible at edges, four round shell corners, no square
interior corner, floating pill header, crisp text on brightest mesh areas.

## 7. Post-port README touch-up
After the port passes all gates, update the README screenshot caption/theme
mention ("black-and-gold theme") to describe the frosted-glass light+dark
design. Do not change anything else in the README.

## 8. Done gates (all must be ticked with evidence in `docs/PORT-EVIDENCE.md`)

- [x] Tokens copied 1:1; gold accent pair kept + `--mg-accent-fg` defined; WCAG ratios recorded; single switch-on colour; no second decorative accent or stray blue.
- [x] Frameless transparent window; one pill header titlebar; drag region works; interactive children clickable.
- [x] Traffic lights top-left close→minimize→zoom, 14px PNGs in 46×48 hits, hover glyphs, real focus dim, aria-labels, real actions, CSS circle fallback.
- [x] Light + dark both ship; first run follows OS; manual choice persists (`donpely.theme.mode`); no first-paint flash; old `light` state/`body.light` removed.
- [x] Mesh on `body`; `.mg-window` inset positioning; radii only 24/20/18/16/999; 14/12 rhythm; no square interior corners.
- [x] Inter + JetBrains Mono bundled; system fallback; Phosphor icons; no emoji/text glyph icons.
- [x] All six views re-skinned; charts tokenised; modals + toasts portaled to `body` and unclipped; switches single on-colour.
- [x] Solid-token fallback, reduced-motion, reduced-transparency handled.
- [x] Screenshot matrix complete light + dark; `npm run build` passes; `npm run test:js` + `cargo test` pass; packaged build verified; `docs/PORT-EVIDENCE.md` complete; Rust backend/tracker/collector/tray untouched.
