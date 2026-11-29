// Web Analytics Dev by Don PELY — tracker tests (node:test + vm with DOM stubs).
import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import vm from 'node:vm';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const TRACKER = fs.readFileSync(path.join(here, '..', 'tracker', 't.js'), 'utf8');

function makeCtx({ site = 'Example.COM', src = 'http://127.0.0.1:3415/t.js', search = '', referrer = '', beacon = true } = {}) {
  const beacons = [];
  const fetches = [];
  const listeners = {};
  const win = {
    screen: { width: 1920 },
    innerWidth: 1280,
    addEventListener: (type, fn) => {
      listeners[`win:${type}`] = fn;
    },
  };
  const sandbox = {
    window: win,
    document: {
      currentScript: site === null ? null : { getAttribute: () => site, src },
      readyState: 'complete',
      referrer,
      addEventListener: (type, fn) => {
        listeners[`doc:${type}`] = fn;
      },
    },
    navigator: {
      userAgent: 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/120.0',
      language: 'en-US',
      sendBeacon: beacon
        ? (url, body) => {
            beacons.push({ url, body: String(body) });
            return true;
          }
        : undefined,
    },
    location: { pathname: '/pricing', search, hostname: 'example.com' },
    sessionStorage: {
      _m: new Map(),
      getItem(k) { return this._m.get(k) || null; },
      setItem(k, v) { this._m.set(k, v); },
    },
    fetch: (url, opts) => {
      fetches.push({ url, body: opts && opts.body });
      return Promise.resolve({});
    },
    setInterval: () => 0, // stubbed: must never schedule real timers in tests
    clearInterval: () => {},
    URL,
    URLSearchParams,
    console,
  };
  sandbox.globalThis = sandbox;
  const ctx = vm.createContext(sandbox);
  vm.runInContext(TRACKER, ctx, { filename: 't.js' });
  return { win, beacons, fetches, listeners };
}

const payload = (b) => JSON.parse(b.body);

describe('tracker/t.js', () => {
  it('sends nothing without data-site', () => {
    const { win, beacons, fetches } = makeCtx({ site: null });
    assert.equal(win.wadev, undefined);
    assert.equal(beacons.length, 0);
    assert.equal(fetches.length, 0);
  });

  it('sends a pageview to /e derived from the script src', () => {
    const { beacons } = makeCtx();
    assert.equal(beacons.length, 1);
    assert.equal(beacons[0].url, 'http://127.0.0.1:3415/e');
    const p = payload(beacons[0]);
    assert.equal(p.site, 'example.com'); // lowercased
    assert.equal(p.kind, 'pageview');
    assert.equal(p.path, '/pricing');
    assert.equal(p.device, 'desktop');
    assert.equal(p.browser, 'Chrome');
    assert.equal(p.os, 'Windows');
    assert.equal(p.lang, 'en-US');
    assert.ok(p.visitor && p.session);
    assert.ok(!('cookie' in p));
  });

  it('falls back to fetch when sendBeacon is unavailable', async () => {
    const { beacons, fetches } = makeCtx({ beacon: false });
    assert.equal(beacons.length, 0);
    await new Promise((r) => setTimeout(r, 20)); // let the promise chain flush
    assert.equal(fetches.length, 1);
    assert.equal(fetches[0].url, 'http://127.0.0.1:3415/e');
    assert.equal(JSON.parse(fetches[0].body).kind, 'pageview');
  });

  it('reads UTM params and external referrers', () => {
    const { beacons } = makeCtx({
      search: '?utm_source=newsletter&utm_medium=email&utm_campaign=launch',
      referrer: 'https://google.com/search',
    });
    const p = payload(beacons[0]);
    assert.equal(p.source, 'newsletter');
    assert.equal(p.medium, 'email');
    assert.equal(p.campaign, 'launch');
  });

  it('ignores same-host referrers', () => {
    const { beacons } = makeCtx({ referrer: 'https://example.com/blog' });
    const p = payload(beacons[0]);
    assert.equal(p.source, '');
    assert.equal(p.medium, 'referral');
  });

  it('exposes wadev() custom events', () => {
    const { win, beacons } = makeCtx();
    win.wadev('Signup');
    assert.equal(beacons.length, 2);
    const p = payload(beacons[1]);
    assert.equal(p.kind, 'event');
    assert.equal(p.name, 'Signup');
  });

  it('fires class-based events on click', () => {
    const { beacons, listeners } = makeCtx();
    const onClick = listeners['doc:click'];
    assert.ok(onClick, 'tracker should listen for clicks');
    onClick({ target: { closest: () => ({ className: 'btn wadev-event-Purchase' }) } });
    assert.equal(beacons.length, 2);
    assert.equal(payload(beacons[1]).name, 'Purchase');
  });
});
