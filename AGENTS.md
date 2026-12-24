# AGENTS.md — Web Analytics Dev frosted-glass port (READ FIRST, EVERY SESSION)

**Status: the frosted-glass port is DONE and GATE 0 is CLOSED (2026-12-23).**
Evidence, measured contrast ratios, the screenshot matrix and the ticked Done
gates are in `docs/PORT-EVIDENCE.md`. The UI is on the Don PELY frosted-glass
design (light + dark); new work starts from the ported UI. Keep it a pure design
system: no second accent, no stray blue, tokens/radii/fonts as ported.

## Read in this order (do not skip, do not guess)

1. `docs/FROSTED-GLASS-PORT.md` (this repo) — **the complete, locked port
   plan and implementation list for Web Analytics Dev.** Read it end to end
   before touching any file.
2. `C:\dev\appbuilddev\appbuildtemplate\AGENTS.md`
3. `C:\dev\appbuilddev\appbuildtemplate\guide\DESIGN.md` — **normative** design
   guide (every "must / never / only" is a pass/fail gate).
4. `C:\dev\appbuilddev\appbuildtemplate\guide\EXECUTION.md` — 100x speed +
   mandatory sub-agents.
5. `C:\dev\appbuilddev\appbuildtemplate\guide\GATES.md` — **section B (Design
   gates) only** applies to this port; repo/rename/license/installer gates do
   not (keep this repo's existing PolyForm Noncommercial license, product name, identifier).
6. Design assets to copy (never edit values):
   - `C:\dev\appbuilddev\appbuildtemplate\assets\design-reference\muse-frosted-glass\tokens.css`
   - `C:\dev\appbuilddev\appbuildtemplate\assets\design-reference\muse-frosted-glass\traffic\` (6 PNGs)
7. Working code references (read-only; DESIGN.md wins on any conflict):
   - `C:\dev\appbuilddev\appbuildtemplate\scaffold\src\lib\theme.ts`
   - `C:\dev\appbuilddev\appbuildtemplate\scaffold\src\lib\TrafficLights.svelte`
   - `C:\dev\appbuilddev\whousedmydata\app\src\components\TrafficLights.tsx` (finished React example)
   - `C:\dev\appbuilddev\whousedmydata\app\src\theme.css` (ported tokens example)

## GATE 0 — Design-first gate (blocking; overrides every other task)

**The frosted-glass port is the first task. It is a gate, not a feature.**

- **No new feature, bug fix, refactor, redesign, release, or roadmap item may
  be started, planned, coded, or merged until this port passes every item in
  `docs/FROSTED-GLASS-PORT.md` → Done gates, with evidence in
  `docs/PORT-EVIDENCE.md`.**
- If the owner asks for new work while the gate is open: tell the owner the
  design port gate is still open, finish the port first, then do the new work.
  Do not mix new features into the port.
- Land the port on its own branch/commits. Feature work starts from the ported
  UI, never from the old design.
- Closing the gate requires: all Done gates ticked with evidence, light+dark
  screenshots for every listed screen/state, WCAG ratios recorded, build(s)
  passing.
- Only the owner can waive this gate. Any waiver must be written in
  `docs/PORT-EVIDENCE.md` quoting the owner's words.
- **Gate status: CLOSED 2026-12-23.** All Phase 0–3 items and all Done gates
  are ticked in `docs/FROSTED-GLASS-PORT.md` with evidence in
  `docs/PORT-EVIDENCE.md`; no waiver was used.

## Locked decisions (do not re-litigate)

- **Stack stays as-is.** Tauri 2 + Rust + React 19 + TypeScript + Vite. Do not
  convert to Svelte. Design system is CSS.
- **Accent:** keep **gold** — the template's copied gold tokens
  (`oklch(0.82 0.15 88)` / `oklch(0.48 0.1 72)`) already match this app's
  brand. One accent only; the old `--accent-2` amber stops being a second
  decorative accent.
- **Product name (`Web Analytics Dev`), identifier
  (`com.donpely.web-analytics-dev`), license (PolyForm Noncommercial), Rust backend (store,
  analytics, collector, monitor, tray, notifications), tracker `t.js`,
  collector-server, API, settings keys: unchanged.**
- Do not touch `src-tauri/src/`, `tracker/`, `collector-server/`, `tests/`.

## Hard rules (hallucination = defect)

- Never invent token values, radii, blur, shadows, colours, fonts, or file
  paths. Copy `tokens.css` 1:1 and the six traffic PNGs verbatim.
- Work 100x fast: spawn sub-agents in parallel for independent streams
  (design foundation, screen re-skin, verification) and integrate as lead.
- Evidence before claims: run the build, take light+dark screenshots of every
  screen and state listed in `docs/FROSTED-GLASS-PORT.md`, and record results
  in `docs/PORT-EVIDENCE.md`.
- Everything you create stays inside this repo folder (temp screenshots may
  live in the system temp folder).

## Done means

Every checkbox in `docs/FROSTED-GLASS-PORT.md` → **Done gates** is checked,
with the evidence written in `docs/PORT-EVIDENCE.md`.
