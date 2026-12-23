#!/usr/bin/env node
// Dev-only screenshot matrix for the frosted-glass port (NOT bundled, not imported by the app).
// Runs the built UI in headless Chromium (Playwright) with a window.__TAURI_INTERNALS__
// mock so every view renders without the Rust backend. Mock payload shapes mirror
// src/lib/types.ts and the demo seed in src-tauri/src/demo.rs.
//
// Usage (from webanalyticsdev/):
//   npx vite preview --port 4179 --strictPort &
//   PLAYWRIGHT_DIR=../musecligui/muse-cli-gui-desktop/node_modules/playwright node scripts/shoot-frosted.mjs
// Output: docs/screenshots/frosted-glass/<theme>-<name>.png

import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import { dirname, join, resolve } from 'node:path';
import { mkdirSync } from 'node:fs';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const OUT = join(ROOT, 'docs', 'screenshots', 'frosted-glass');
mkdirSync(OUT, { recursive: true });

const pwPath = resolve(ROOT, process.env.PLAYWRIGHT_DIR || '../musecligui/muse-cli-gui-desktop/node_modules/playwright');
const { chromium } = createRequire(join(pwPath, 'x.js'))(pwPath);
const BASE = process.env.SHOOT_URL || 'http://127.0.0.1:4179/';

// ---- Tauri invoke mock (installed with page.addInitScript) ----
function installMock(opts) {
  const NOW = Date.now();
  const DAY = 86400000;
  const MIN = 60000;
  const sites = [
    { id: 's1', domain: 'demo-shop.example.com', name: '🟣 Demo Shop (demo)', timezone: 'UTC', createdAt: NOW - 40 * DAY },
    { id: 's2', domain: 'demo-blog.example.com', name: '🟣 Demo Blog (demo)', timezone: 'UTC', createdAt: NOW - 40 * DAY },
    { id: 's3', domain: 'demo-docs.example.com', name: '🟣 Demo Docs (demo)', timezone: 'UTC', createdAt: NOW - 40 * DAY },
  ];
  const monitors = [
    { id: 'm1', name: 'Demo Shop (demo)', url: 'https://example.com/', intervalSec: 60, timeoutMs: 10000, expectStatus: 200, enabled: true, status: 'up', lastCheckAt: NOW - 22 * 1000, lastLatencyMs: 142, lastPingMs: 23, lastError: null, consecutiveFails: 0, createdAt: NOW - 12 * DAY },
    { id: 'm2', name: 'Demo Blog (demo)', url: 'https://example.org/', intervalSec: 60, timeoutMs: 10000, expectStatus: 200, enabled: true, status: 'down', lastCheckAt: NOW - 35 * 1000, lastLatencyMs: 894, lastPingMs: 41, lastError: 'HTTP 502 Bad Gateway', consecutiveFails: 3, createdAt: NOW - 9 * DAY },
    { id: 'm3', name: 'Demo Docs (demo)', url: 'https://example.net/docs', intervalSec: 120, timeoutMs: 10000, expectStatus: 200, enabled: false, status: 'unknown', lastCheckAt: NOW - 3 * 3600000, lastLatencyMs: 210, lastPingMs: 38, lastError: null, consecutiveFails: 0, createdAt: NOW - 5 * DAY },
  ];
  const incidents = [
    { id: 'i1', monitorId: 'm2', name: 'Demo Blog (demo)', url: 'https://example.org/', error: 'HTTP 502 Bad Gateway', startedAt: NOW - 18 * MIN, resolvedAt: null, notifiedDown: true, notifiedUp: false },
    { id: 'i2', monitorId: 'm1', name: 'Demo Shop (demo)', url: 'https://example.com/', error: 'Timeout after 10000ms', startedAt: NOW - 2 * DAY, resolvedAt: NOW - 2 * DAY + 11 * MIN, notifiedDown: true, notifiedUp: true },
    { id: 'i3', monitorId: 'm2', name: 'Demo Blog (demo)', url: 'https://example.org/', error: 'DNS lookup failed', startedAt: NOW - 6 * DAY, resolvedAt: NOW - 6 * DAY + 26 * MIN, notifiedDown: true, notifiedUp: true },
  ];
  const funnels = [
    { id: 'f1', site: 'demo-shop.example.com', name: 'Signup flow (demo)', steps: [{ kind: 'page', match: '/pricing' }, { kind: 'event', match: 'Signup' }], createdAt: NOW - 8 * DAY },
  ];
  let settings = {
    collectorPort: 3416, collectorEnabled: true, notificationsEnabled: true, notifyOnRecovery: false,
    theme: '', demoSeeded: true, onboarded: opts.onboarded !== false,
    remoteUrl: 'https://hits.example.com:3416', remoteToken: 'demo-secret-token', remoteLastSync: NOW - 2 * 3600000,
  };
  const fmtDate = (ms) => new Date(ms).toISOString().slice(0, 10);
  const series = (days) => Array.from({ length: days }, (_, i) => {
    const d = NOW - (days - 1 - i) * DAY;
    const wave = 1 + 0.22 * Math.sin(i / 3.1) + (i % 7 === 0 || i % 7 === 6 ? 0.16 : 0);
    const visitors = Math.round(336 * wave);
    return { date: fmtDate(d), visitors, pageviews: Math.round(visitors * 1.62), events: Math.round(visitors * 0.24) };
  });
  const rows = (pairs) => pairs.map(([name, count]) => ({ name, count }));
  const heatmap = Array.from({ length: 7 }, (_, d) =>
    Array.from({ length: 24 }, (_, h) => Math.round(40 + 230 * Math.max(0, Math.sin(((h - 5) / 24) * Math.PI)) * (d === 0 || d === 6 ? 1.2 : 1))),
  );
  const dashboard = (days) => {
    const s = series(days || 30);
    const sum = (k) => s.reduce((a, p) => a + p[k], 0);
    return {
      totals: {
        visitors: sum('visitors'), sessions: Math.round(sum('visitors') * 1.08), pageviews: sum('pageviews'), events: sum('events'),
        visitorsChange: 12.4, sessionsChange: 9.8, pageviewsChange: 15.1, eventsChange: -3.2,
      },
      timeseries: s,
      heatmap,
      pages: rows([['/', 4820], ['/pricing', 2140], ['/blog/hello-world', 1680], ['/docs/install', 1215], ['/features', 980], ['/about', 540]]),
      sources: rows([['google.com', 4120], ['(direct)', 2860], ['news.ycombinator.com', 1340], ['github.com', 870], ['reddit.com', 610]]),
      mediums: rows([['organic', 4310], ['direct', 2860], ['referral', 2110], ['social', 940], ['email', 420]]),
      campaigns: rows([['launch', 680], ['spring-sale', 310]]),
      customEvents: rows([['Signup', 543], ['Purchase', 399], ['Download', 218], ['Contact', 118]]),
      devices: rows([['Desktop', 7420], ['Mobile', 3980], ['Tablet', 420]]),
      browsers: rows([['Chrome', 7240], ['Safari', 2140], ['Firefox', 1320], ['Edge', 1120]]),
      countries: rows([['US', 4520], ['DE', 2140], ['IN', 1680], ['GB', 1310], ['BR', 720], ['FR', 560]]),
    };
  };
  const recentHits = [
    { t: NOW - 12 * 1000, site: 'demo-shop.example.com', path: '/pricing', kind: 'pageview', name: '', country: 'DE', device: 'mobile', browser: 'Safari' },
    { t: NOW - 34 * 1000, site: 'demo-blog.example.com', path: '/blog/hello-world', kind: 'pageview', name: '', country: 'US', device: 'desktop', browser: 'Chrome' },
    { t: NOW - 51 * 1000, site: 'demo-shop.example.com', path: '/pricing', kind: 'event', name: 'Signup', country: 'GB', device: 'desktop', browser: 'Firefox' },
    { t: NOW - 78 * 1000, site: 'demo-docs.example.com', path: '/docs/install', kind: 'pageview', name: '', country: 'IN', device: 'desktop', browser: 'Chrome' },
    { t: NOW - 120 * 1000, site: 'demo-shop.example.com', path: '/', kind: 'pageview', name: '', country: 'BR', device: 'mobile', browser: 'Chrome' },
    { t: NOW - 162 * 1000, site: 'demo-blog.example.com', path: '/', kind: 'pageview', name: '', country: 'FR', device: 'tablet', browser: 'Safari' },
  ];
  const realtime = opts.realtimeEmpty
    ? { total: 0, bySite: [], recent: [] }
    : { total: 14, bySite: rows([['demo-shop.example.com', 8], ['demo-blog.example.com', 4], ['demo-docs.example.com', 2]]), recent: recentHits };
  const checks = (id, hours) => Array.from({ length: 120 }, (_, i) => ({
    t: NOW - (120 - i) * 18 * MIN, monitorId: id, ok: !(id === 'm2' && i > 104),
    status: id === 'm2' && i > 104 ? 502 : 200, latencyMs: id === 'm2' && i > 104 ? 894 : 120 + ((i * 13) % 60),
    pingMs: 24 + (i % 9), error: id === 'm2' && i > 104 ? 'HTTP 502 Bad Gateway' : null,
  }));
  const snippet = '<script defer src="http://127.0.0.1:3416/t.js"\ndata-site="demo-shop.example.com"></script>';
  const handlers = {
    sites_list: () => sites,
    sites_remove: (a) => sites.filter((s) => s.id !== a.id),
    sites_add: (a) => ({ id: 's9', domain: a.domain, name: a.name || a.domain, timezone: a.timezone || 'UTC', createdAt: Date.now() }),
    sites_snippet: () => snippet,
    sites_snippet_remote: () => '<script defer src="https://hits.example.com:3416/t.js"\ndata-site="demo-shop.example.com"></script>',
    analytics_query: (a) => dashboard(a.days),
    analytics_realtime: () => realtime,
    export_csv: () => ({ filename: 'wadev-export.csv', csv: 'date,visitors\n', rows: 30, total: 30, truncated: false }),
    funnels_list: () => funnels,
    funnels_add: (a) => ({ id: 'f2', site: a.site, name: a.name, steps: a.steps, createdAt: Date.now() }),
    funnels_remove: () => funnels,
    funnel_report: () => ({
      sessions: 4820, overallConversion: 21.7,
      steps: [
        { label: 'Page: /pricing', count: 2140, pctOfFirst: 100, pctOfPrev: 100 },
        { label: 'Event: Signup', count: 543, pctOfFirst: 25.4, pctOfPrev: 25.4 },
      ],
    }),
    monitors_list: () => monitors,
    monitors_add: (a) => ({ ...monitors[0], id: 'm9', name: a.name, url: a.url, intervalSec: a.intervalSec, timeoutMs: a.timeoutMs }),
    monitors_update: (a) => ({ ...monitors.find((m) => m.id === a.id), ...a.patch }),
    monitors_remove: (a) => monitors.filter((m) => m.id !== a.id),
    monitors_check: () => true,
    monitors_stats: () => [
      { id: 'm1', checks: 1440, up: 1440, uptimePct: 100, p50Ms: 128 },
      { id: 'm2', checks: 140, up: 137, uptimePct: 97.86, p50Ms: 210 },
      { id: 'm3', checks: 60, up: 60, uptimePct: 100, p50Ms: 204 },
    ],
    monitors_checks: (a) => checks(a.monitorId || 'm2', a.hours),
    incidents_list: () => incidents,
    settings_get: () => settings,
    settings_save: (a) => { settings = { ...settings, ...a.patch }; return settings; },
    notify_test: () => { if (opts.failNotify) throw 'Notification permission denied.'; return true; },
    collector_status: () => ({ running: settings.collectorEnabled, port: settings.collectorEnabled ? settings.collectorPort : null }),
    demo_seed: () => true,
    data_reset: () => true,
    app_info: () => ({ name: 'Web Analytics Dev', version: '0.1.5', author: 'Don PELY', platform: 'windows' }),
    remote_sync: () => ({ imported: 42, skipped: 3, latest: Date.now() }),
    'plugin:event|listen': () => 1,
    'plugin:event|unlisten': () => null,
    'plugin:event|emit': () => null,
    'plugin:window|close': () => null,
    'plugin:window|minimize': () => null,
    'plugin:window|toggle_maximize': () => null,
  };
  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: 'main' }, currentWebview: { windowLabel: 'main', label: 'main' } },
    transformCallback: () => Math.floor(Math.random() * 1e9),
    convertFileSrc: (p) => p,
    invoke: async (cmd, args) => {
      const h = handlers[cmd];
      if (!h) throw `mock: no handler for ${cmd}`;
      return h(args || {});
    },
  };
}

const shot = async (page, theme, name, clip) => {
  const file = join(OUT, `${theme}-${name}.png`);
  await page.screenshot({ path: file, ...(clip ? { clip } : {}) });
  console.log(`shot ${theme}-${name}.png`);
};

async function newPage(browser, { theme = 'light', width = 1280, height = 840, mock = {} } = {}) {
  const ctx = await browser.newContext({ viewport: { width, height }, deviceScaleFactor: 1, colorScheme: theme });
  const page = await ctx.newPage();
  await page.addInitScript(installMock, mock);
  const modalOnLoad = mock.onboarded === false;
  if (modalOnLoad) {
    // Modal blocks the header controls: seed the stored theme before first paint instead.
    await page.addInitScript((t) => {
      try {
        localStorage.setItem('donpely.theme.mode', t);
      } catch {}
    }, theme);
  }
  const errors = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
  await page.goto(BASE, { waitUntil: 'networkidle' });
  if (!modalOnLoad) {
    if (theme === 'dark') {
      await page.getByRole('button', { name: 'Dark', exact: true }).click();
    } else {
      await page.getByRole('button', { name: 'Light', exact: true }).click();
    }
  }
  await page.waitForSelector('#view');
  page.__errors = errors;
  return { ctx, page };
}

async function main() {
  const browser = await chromium.launch({ headless: true });
  const allErrors = [];

  for (const theme of ['light', 'dark']) {
    // 1. Overview with active filter (row clicked) + hover state
    {
      const { ctx, page } = await newPage(browser, { theme });
      await page.waitForSelector('.kpi .value');
      await page.locator('table.rows tr[data-filter]').first().click();
      await page.waitForSelector('#filter-bar');
      await page.locator('table.rows tr[data-filter]').nth(1).hover();
      await page.waitForTimeout(200);
      await shot(page, theme, 'overview-filtered');
      // traffic lights: hover + unfocused crops
      await page.locator('.mg-traffic-group').hover();
      await shot(page, theme, 'traffic-hover', { x: 0, y: 0, width: 380, height: 110 });
      await page.mouse.move(640, 400);
      await shot(page, theme, 'traffic-rest', { x: 0, y: 0, width: 380, height: 110 });
      await page.evaluate(() => window.dispatchEvent(new Event('blur')));
      await page.waitForTimeout(100);
      await shot(page, theme, 'traffic-unfocused', { x: 0, y: 0, width: 380, height: 110 });
      allErrors.push(...page.__errors);
      await ctx.close();
    }

    // 1b. Overview maximized-size window
    {
      const { ctx, page } = await newPage(browser, { theme, width: 1600, height: 1000 });
      await page.waitForSelector('.kpi .value');
      await page.getByRole('button', { name: /Export CSV/ }).scrollIntoViewIfNeeded();
      await shot(page, theme, 'overview-maximized');
      allErrors.push(...page.__errors);
      await ctx.close();
    }

    // 2. Realtime (live feed)
    {
      const { ctx, page } = await newPage(browser, { theme });
      await page.locator('#nav button[data-view="realtime"]').click();
      await page.waitForSelector('.feed-item');
      await shot(page, theme, 'realtime');
      allErrors.push(...page.__errors);
      await ctx.close();
    }

    // 2b. Realtime empty state
    {
      const { ctx, page } = await newPage(browser, { theme, mock: { realtimeEmpty: true } });
      await page.locator('#nav button[data-view="realtime"]').click();
      await page.waitForSelector('.view-title');
      await page.waitForTimeout(300);
      await shot(page, theme, 'realtime-empty');
      allErrors.push(...page.__errors);
      await ctx.close();
    }

    // 3. Funnels with report open
    {
      const { ctx, page } = await newPage(browser, { theme });
      await page.locator('#nav button[data-view="funnels"]').click();
      await page.waitForSelector('.mon');
      await page.getByRole('button', { name: 'Report' }).click();
      await page.waitForSelector('.bar');
      await page.waitForTimeout(200);
      await shot(page, theme, 'funnels-report');
      await page.getByRole('button', { name: 'New funnel' }).click();
      await page.waitForSelector('#modal-card');
      await shot(page, theme, 'funnels-new-modal');
      allErrors.push(...page.__errors);
      await ctx.close();
    }

    // 4. Uptime (monitors up+down, incident, history modal)
    {
      const { ctx, page } = await newPage(browser, { theme });
      await page.locator('#nav button[data-view="uptime"]').click();
      await page.waitForSelector('.mon');
      await page.waitForTimeout(300);
      await shot(page, theme, 'uptime');
      await page.locator('.mon').nth(1).getByRole('button', { name: 'History' }).click();
      await page.waitForSelector('#modal-card .tick');
      await shot(page, theme, 'uptime-history-modal');
      allErrors.push(...page.__errors);
      await ctx.close();
    }

    // 5. Sites + snippet modal
    {
      const { ctx, page } = await newPage(browser, { theme });
      await page.locator('#nav button[data-view="sites"]').click();
      await page.waitForSelector('.mon');
      await shot(page, theme, 'sites');
      await page.locator('.mon').first().getByRole('button', { name: 'Snippet', exact: true }).first().click();
      await page.waitForSelector('#modal-card pre');
      await shot(page, theme, 'sites-snippet-modal');
      allErrors.push(...page.__errors);
      await ctx.close();
    }

    // 6. Settings (+ toasts ok and error)
    {
      const { ctx, page } = await newPage(browser, { theme, mock: { failNotify: true } });
      await page.locator('#nav button[data-view="settings"]').click();
      await page.waitForSelector('.mg-switch');
      await page.waitForTimeout(200);
      await shot(page, theme, 'settings');
      await page.getByRole('button', { name: 'Reload demo data' }).click();
      await page.getByRole('button', { name: 'Send test notification' }).click();
      await page.waitForSelector('.toast.error');
      await page.waitForTimeout(150);
      await shot(page, theme, 'toasts');
      allErrors.push(...page.__errors);
      await ctx.close();
    }

    // 7. Onboarding modal (first run)
    {
      const { ctx, page } = await newPage(browser, { theme, mock: { onboarded: false } });
      await page.waitForSelector('#modal-card');
      await page.waitForTimeout(150);
      await shot(page, theme, 'onboarding-modal');
      allErrors.push(...page.__errors);
      await ctx.close();
    }

    // 1c. Overview scrolled to the heatmap
    {
      const { ctx, page } = await newPage(browser, { theme });
      await page.waitForSelector('.kpi .value');
      await page.locator('.heatmap').scrollIntoViewIfNeeded();
      await page.waitForTimeout(200);
      await shot(page, theme, 'overview-heatmap');
      allErrors.push(...page.__errors);
      await ctx.close();
    }

    // 9. Reduced transparency (media query) + solid-token fallback (forced branch values)
    {
      const { ctx, page } = await newPage(browser, { theme });
      await page.waitForSelector('.kpi .value');
      // Force the solid-token fallback branch: same solid tokens as the @supports-not
      // and prefers-reduced-transparency blocks, blur removed.
      const solid = theme === 'dark'
        ? ':root[data-theme=dark]{--mg-panel:rgb(46 46 58/1);--mg-sidebar:rgb(58 58 72/1);--mg-card:rgb(68 68 82/1);--mg-sunken:rgb(48 48 60/1)}'
        : ':root{--mg-panel:rgb(242 242 245/1);--mg-sidebar:rgb(255 255 255/1);--mg-card:rgb(255 255 255/1);--mg-sunken:rgb(240 240 244/1)}';
      await page.addStyleTag({
        content: solid + '*{backdrop-filter:none!important;-webkit-backdrop-filter:none!important}',
      });
      await page.waitForTimeout(100);
      await shot(page, theme, 'overview-fallback-solid');
      allErrors.push(...page.__errors);
      await ctx.close();
    }
  }

  // 10. Behaviour checks (theme follow/persist, reduced transparency token)
  const checks = [];
  const expect = (name, actual, wanted) => {
    const ok = String(actual) === String(wanted);
    checks.push({ ok, name, actual, wanted });
    console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}: got ${actual}, want ${wanted}`);
  };
  {
    const ctx = await browser.newContext({ viewport: { width: 1280, height: 840 }, colorScheme: 'dark' });
    const page = await ctx.newPage();
    await page.addInitScript(installMock, {});
    await page.goto(BASE, { waitUntil: 'domcontentloaded' });
    expect('first run follows OS dark', await page.evaluate(() => document.documentElement.dataset.theme), 'dark');
    await page.waitForSelector('.kpi .value');
    await page.getByRole('button', { name: 'Light', exact: true }).click();
    expect('manual Light applied', await page.evaluate(() => document.documentElement.dataset.theme), 'light');
    expect('stored key donpely.theme.mode', await page.evaluate(() => localStorage.getItem('donpely.theme.mode')), 'light');
    await page.reload({ waitUntil: 'domcontentloaded' });
    expect('manual choice persists after reload', await page.evaluate(() => document.documentElement.dataset.theme), 'light');
    await page.getByRole('button', { name: 'System', exact: true }).click();
    expect('System follows live OS (dark)', await page.evaluate(() => document.documentElement.dataset.theme), 'dark');
    await page.emulateMedia({ colorScheme: 'light' });
    await page.waitForTimeout(100);
    expect('System follows live OS (light)', await page.evaluate(() => document.documentElement.dataset.theme), 'light');
    await page.emulateMedia({ reducedTransparency: 'reduce' });
    const rtSupported = await page.evaluate(() => matchMedia('(prefers-reduced-transparency: reduce)').matches);
    if (rtSupported) {
      expect('reduced-transparency solid --mg-panel', await page.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue('--mg-panel').trim()), 'rgb(242 242 245 / 1)');
    } else {
      console.log('INFO  prefers-reduced-transparency not supported by this Chromium/WebView2 — @media rule present in CSS; solid-token fallback screenshotted via forced fallback branch');
    }
    await page.emulateMedia({ reducedMotion: 'reduce', reducedTransparency: 'no-preference' });
    const dur = await page.evaluate(() => getComputedStyle(document.querySelector('.live-pill .dot')).animationDuration);
    const rmMatches = await page.evaluate(() => matchMedia('(prefers-reduced-motion: reduce)').matches);
    expect('reduced-motion media matches', rmMatches, true);
    expect('reduced-motion disables pulse (' + dur + ')', parseFloat(dur) <= 0.001, true);
    await ctx.close();
  }
  const failedChecks = checks.filter((c) => !c.ok).length;
  if (failedChecks) allErrors.push(`${failedChecks} behaviour check(s) failed`);

  await browser.close();
  if (allErrors.length) {
    console.error('PAGE ERRORS:\n' + [...new Set(allErrors)].join('\n'));
    process.exitCode = 1;
  } else {
    console.log('No page/console errors.');
  }
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
