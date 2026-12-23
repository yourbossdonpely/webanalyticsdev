// Web Analytics Dev by Don PELY — Cloudflare accounts + unified zone dashboard.
import { useEffect, useState } from 'react';
import { ArrowSquareOut, Cloud, Plus, X } from '@phosphor-icons/react';
import { api, errMsg } from '../lib/api';
import type { CfAccountView, CfTraffic, CfZoneView } from '../lib/types';
import { fmtTime } from '../components/charts';

function fmtBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  const units = ['KB', 'MB', 'GB', 'TB'];
  let v = bytes / 1024;
  let u = 0;
  while (v >= 1024 && u < units.length - 1) {
    v /= 1024;
    u += 1;
  }
  return `${v >= 100 ? Math.round(v) : Math.round(v * 10) / 10} ${units[u]}`;
}

function statusDot(status: string): string {
  if (status === 'active') return 'up';
  if (status === 'pending') return 'unknown';
  return 'down';
}

type HealthLevel = 'ok' | 'warn' | 'attention';

function zoneHealth(z: CfZoneView): { level: HealthLevel; reason: string | null } {
  if (z.paused) return { level: 'warn', reason: 'Paused on Cloudflare' };
  if (z.status === 'pending') return { level: 'attention', reason: 'Pending nameserver setup' };
  if (z.status !== 'active') return { level: 'attention', reason: `Status: ${z.status || 'unknown'}` };
  if (z.developmentMode) return { level: 'warn', reason: 'Development mode on' };
  return { level: 'ok', reason: null };
}

type HealthFilter = 'all' | 'attention' | 'paused' | 'pending';

export default function Cloudflare({
  toast,
  openModal,
  closeModal,
}: {
  toast: (msg: string, isError?: boolean) => void;
  openModal: (content: React.ReactNode) => void;
  closeModal: () => void;
}) {
  const [accounts, setAccounts] = useState<CfAccountView[]>([]);
  const [zones, setZones] = useState<CfZoneView[]>([]);
  const [accountFilter, setAccountFilter] = useState('');
  const [search, setSearch] = useState('');
  const [healthFilter, setHealthFilter] = useState<HealthFilter>('all');
  const [syncing, setSyncing] = useState<string | null>(null);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [trafficDays, setTrafficDays] = useState(7);
  const [traffic, setTraffic] = useState<CfTraffic[] | null>(null);
  const [trafficStale, setTrafficStale] = useState(false);
  const [trafficLoading, setTrafficLoading] = useState(false);

  const loadAccounts = () => {
    api
      .listCfAccounts()
      .then(setAccounts)
      .catch((e) => toast(`Load accounts: ${errMsg(e)}`, true));
  };

  const loadZones = (accountId: string | null) => {
    api
      .listCfZones(accountId || null)
      .then(setZones)
      .catch((e) => toast(`Load zones: ${errMsg(e)}`, true));
  };

  useEffect(() => {
    loadAccounts();
    loadZones(null);
  }, []);

  useEffect(() => {
    loadZones(accountFilter || null);
  }, [accountFilter]);

  const trafficAccountId = accountFilter || accounts[0]?.id || '';
  useEffect(() => {
    if (!trafficAccountId) {
      setTraffic(null);
      return;
    }
    setTrafficLoading(true);
    api
      .cfTraffic(trafficAccountId, trafficDays)
      .then((r) => {
        setTraffic(r.traffic);
        setTrafficStale(r.stale);
      })
      .catch((e) => {
        setTraffic(null);
        if (!String(errMsg(e)).includes('sync zones first')) {
          toast(`Traffic: ${errMsg(e)}`, true);
        }
      })
      .finally(() => setTrafficLoading(false));
  }, [trafficAccountId, trafficDays]);

  const labelOf = (accountId: string) =>
    accounts.find((a) => a.id === accountId)?.label ?? 'Unknown account';

  const syncAccount = (id: string) => {
    setSyncing(id);
    api
      .syncCfZones(id)
      .then((r) => {
        toast(
          `Synced: ${r.imported} new, ${r.updated} updated, ${r.removed} removed.` +
            (r.truncated ? ' Showing first 1000 zones.' : ''),
        );
        loadAccounts();
        loadZones(accountFilter || null);
      })
      .catch((e) => {
        loadAccounts();
        toast(`Sync failed: ${errMsg(e)}`, true);
      })
      .finally(() => setSyncing(null));
  };

  const showConnect = (presetLabel = '') => {
    let label = presetLabel;
    let token = '';
    openModal(
      <>
        <h2>Connect Cloudflare account</h2>
        <p style={{ color: 'var(--muted)' }}>
          Create a token at <strong>dash.cloudflare.com → My Profile → API Tokens</strong> with
          minimum scopes <code>Zone:Read</code> (list sites), <code>Zone Settings:Read</code> and{' '}
          <code>DNS:Read</code>. Tokens stay in your OS keyring on this device only.
        </p>
        <div className="form-row">
          <label>
            Label
            <input
              placeholder="e.g. Client — Acme Corp"
              defaultValue={presetLabel}
              onChange={(e) => (label = e.target.value)}
            />
          </label>
        </div>
        <div className="form-row">
          <label>
            API token
            <input
              type="password"
              placeholder="Paste API token"
              autoComplete="off"
              onChange={(e) => (token = e.target.value)}
            />
          </label>
        </div>
        <div className="modal-actions">
          <button className="btn ghost" onClick={closeModal}>
            Cancel
          </button>
          <button
            className="btn"
            onClick={() => {
              api
                .saveCfAccount(label, token)
                .then((a) => {
                  closeModal();
                  toast(`Account "${a.label}" added — testing…`);
                  loadAccounts();
                  api
                    .testCfAccount(a.id)
                    .then(() => {
                      toast(`Connected "${a.label}". Syncing zones…`);
                      loadAccounts();
                      syncAccount(a.id);
                    })
                    .catch((e) => {
                      loadAccounts();
                      toast(`Saved, but connection test failed: ${errMsg(e)}`, true);
                    });
                })
                .catch((e) => toast(`Add account: ${errMsg(e)}`, true));
            }}
          >
            Save + Connect
          </button>
        </div>
      </>,
    );
  };

  const reconnect = (a: CfAccountView) => {
    let token = '';
    openModal(
      <>
        <h2>Reconnect “{a.label}”</h2>
        <p style={{ color: 'var(--muted)' }}>
          Paste a new token for this account. Nothing changes until the new token verifies —
          canceling keeps everything as is.
        </p>
        <div className="form-row">
          <label>
            New API token
            <input
              type="password"
              placeholder="Paste API token"
              autoComplete="off"
              onChange={(e) => (token = e.target.value)}
            />
          </label>
        </div>
        <div className="modal-actions">
          <button className="btn ghost" onClick={closeModal}>
            Cancel
          </button>
          <button
            className="btn"
            onClick={() => {
              api
                .retokenCfAccount(a.id, token)
                .then(() => {
                  closeModal();
                  toast(`"${a.label}" reconnected — syncing zones…`);
                  loadAccounts();
                  syncAccount(a.id);
                })
                .catch((e) => toast(`Reconnect: ${errMsg(e)}`, true));
            }}
          >
            Save + Reconnect
          </button>
        </div>
      </>,
    );
  };

  const filtered = zones.filter((z) => {
    if (search && !z.name.toLowerCase().includes(search.toLowerCase())) return false;
    if (accountFilter && z.accountId !== accountFilter) return false;
    if (healthFilter === 'paused' && !z.paused) return false;
    if (healthFilter === 'pending' && z.status !== 'pending') return false;
    if (healthFilter === 'attention' && zoneHealth(z).level === 'ok') return false;
    return true;
  });

  const toggleSelect = (id: string) => {
    setSelected((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const bulkImport = (kind: string) => {
    const ids = [...selected];
    api
      .importCfZones(ids, kind)
      .then((r) => {
        const parts = [`${r.created} added`, `${r.reused} already existed`];
        if (r.failed.length > 0) parts.push(`${r.failed.length} failed`);
        toast(`Bulk import: ${parts.join(', ')}.`, r.failed.length > 0);
        setSelected(new Set());
        loadZones(accountFilter || null);
      })
      .catch((e) => toast(`Bulk import: ${errMsg(e)}`, true));
  };

  const troubled = accounts.filter((a) => a.lastStatus === 'revoked' || a.lastStatus === 'error');

  return (
    <>
      <div className="view-title">
        <h2>
          <Cloud size={18} aria-hidden /> Cloudflare sites
        </h2>
        <button className="btn" onClick={() => showConnect()}>
          <Plus size={14} aria-hidden /> Connect account
        </button>
      </div>

      {troubled.length > 0 && (
        <div className="mg-card card" style={{ borderColor: 'var(--down)' }}>
          <h3>⚠ {troubled.length} account{troubled.length > 1 ? 's need' : ' needs'} attention</h3>
          {troubled.map((a) => (
            <div className="incident" key={a.id}>
              <strong>{a.label}</strong> — {a.lastStatus === 'revoked' ? 'token expired or revoked' : a.lastError || 'sync error'}
              <div style={{ marginTop: 6 }}>
                <button className="btn xs ghost" onClick={() => reconnect(a)}>
                  Reconnect
                </button>
              </div>
            </div>
          ))}
        </div>
      )}

      <div className="mg-card card mt">
        <h3>Accounts</h3>
        {accounts.length === 0 && (
          <p style={{ color: 'var(--muted)' }}>
            No Cloudflare accounts yet. Connect one to see every website in one place — then track
            or monitor any zone in one click.
          </p>
        )}
        {accounts.map((a) => {
          const count = zones.filter((z) => z.accountId === a.id).length;
          return (
            <div className="mon" key={a.id}>
              <span className={`status-dot ${a.lastStatus === 'ok' ? 'up' : a.lastStatus === 'unverified' ? 'unknown' : 'down'}`} />
              <div className="mon-info">
                <strong>{a.label}</strong>
                <small>
                  ••••{a.tokenHint} · {count} zones · synced {fmtTime(a.lastSyncAt)}
                  {a.lastError && a.lastStatus !== 'ok' ? ` · ${a.lastError}` : ''}
                </small>
              </div>
              <div style={{ display: 'flex', gap: 6 }}>
                <button
                  className="btn xs ghost"
                  disabled={syncing === a.id}
                  onClick={() => syncAccount(a.id)}
                >
                  {syncing === a.id ? 'Syncing…' : 'Sync now'}
                </button>
                <button
                  className="btn xs ghost"
                  onClick={() => {
                    api
                      .testCfAccount(a.id)
                      .then(() => {
                        toast(`"${a.label}" connected.`);
                        loadAccounts();
                      })
                      .catch((e) => {
                        loadAccounts();
                        toast(`Test failed: ${errMsg(e)}`, true);
                      });
                  }}
                >
                  Test
                </button>
                <button
                  className="btn xs ghost"
                  onClick={() => {
                    let label = a.label;
                    openModal(
                      <>
                        <h2>Rename account</h2>
                        <div className="form-row">
                          <label>
                            Label
                            <input
                              defaultValue={a.label}
                              onChange={(e) => (label = e.target.value)}
                            />
                          </label>
                        </div>
                        <div className="modal-actions">
                          <button className="btn ghost" onClick={closeModal}>
                            Cancel
                          </button>
                          <button
                            className="btn"
                            onClick={() => {
                              api
                                .renameCfAccount(a.id, label)
                                .then(() => {
                                  closeModal();
                                  loadAccounts();
                                })
                                .catch((e) => toast(`Rename: ${errMsg(e)}`, true));
                            }}
                          >
                            Save
                          </button>
                        </div>
                      </>,
                    );
                  }}
                >
                  Rename
                </button>
                <button
                  className="btn xs danger"
                  aria-label={`Remove ${a.label}`}
                  title="Remove account"
                  onClick={() => {
                    if (confirm(`Remove "${a.label}"? Its token is deleted from this device. Imported sites and monitors stay.`)) {
                      api
                        .removeCfAccount(a.id)
                        .then(() => {
                          loadAccounts();
                          loadZones(accountFilter || null);
                        })
                        .catch((e) => toast(`Remove account: ${errMsg(e)}`, true));
                    }
                  }}
                >
                  <X size={12} aria-hidden />
                </button>
              </div>
            </div>
          );
        })}
      </div>

      <div className="mg-card card mt">
        <h3>Websites</h3>
        <div className="form-row">
          <label>
            Search
            <input placeholder="Search zones…" value={search} onChange={(e) => setSearch(e.target.value)} />
          </label>
          <label>
            Account
            <select value={accountFilter} onChange={(e) => setAccountFilter(e.target.value)}>
              <option value="">All accounts ({zones.length})</option>
              {accounts.map((a) => (
                <option key={a.id} value={a.id}>
                  {a.label}
                </option>
              ))}
            </select>
          </label>
          <label>
            Health
            <select value={healthFilter} onChange={(e) => setHealthFilter(e.target.value as HealthFilter)}>
              <option value="all">All</option>
              <option value="attention">Needs attention</option>
              <option value="paused">Paused</option>
              <option value="pending">Pending</option>
            </select>
          </label>
        </div>
        <p style={{ color: 'var(--muted)', fontSize: 12 }}>
          {filtered.length} of {zones.length} zones
        </p>
        {selected.size > 0 && (
          <div className="bulk-bar">
            {selected.size} selected:{' '}
            <button className="btn xs" onClick={() => bulkImport('site')}>
              Track selected
            </button>{' '}
            <button className="btn xs" onClick={() => bulkImport('monitor')}>
              Monitor selected
            </button>{' '}
            <button className="btn xs ghost" onClick={() => setSelected(new Set())}>
              ✕ clear
            </button>
          </div>
        )}
        {filtered.length === 0 && (
          <p style={{ color: 'var(--muted)' }}>
            {zones.length === 0 ? 'No zones yet — sync an account to load them.' : 'No zones match the current filters.'}
          </p>
        )}
        {filtered.map((z) => (
          <div className="mon" key={z.id}>
            <input
              type="checkbox"
              checked={selected.has(z.id)}
              onChange={() => toggleSelect(z.id)}
              aria-label={`Select ${z.name}`}
            />
            <span className={`status-dot ${statusDot(z.status)}`} title={z.status} />
            <div className="mon-info">
              <strong>
                {z.name}{' '}
                {z.siteId && <small style={{ color: 'var(--up)' }}>Tracked ✓</small>}{' '}
                {z.monitorId && <small style={{ color: 'var(--up)' }}>Monitored ✓</small>}{' '}
                {(() => {
                  const h = zoneHealth(z);
                  return h.reason ? (
                    <small style={{ color: h.level === 'attention' ? 'var(--down)' : 'var(--warn)' }}>
                      {h.reason}
                    </small>
                  ) : null;
                })()}
              </strong>
              <small>
                {labelOf(z.accountId)} · {z.plan || 'plan unknown'}
                {z.paused ? ' · paused' : ''}
                {z.sslMode ? ` · SSL ${z.sslMode}` : ''} · synced {fmtTime(z.syncedAt)}
              </small>
            </div>
            <div style={{ display: 'flex', gap: 6 }}>
              <button
                className="btn xs ghost"
                onClick={() => {
                  api
                    .importCfZoneSite(z.id)
                    .then((o) =>
                      toast(
                        o.created
                          ? `Tracking ${z.name} — paste the snippet to start.`
                          : `${z.name} is already tracked.`,
                      ),
                    )
                    .then(() => loadZones(accountFilter || null))
                    .catch((e) => toast(`Track: ${errMsg(e)}`, true));
                }}
              >
                Track
              </button>
              <button
                className="btn xs ghost"
                onClick={() => {
                  api
                    .importCfZoneMonitor(z.id)
                    .then((o) =>
                      toast(
                        o.created
                          ? `Monitoring ${z.name} — first check running…`
                          : `${z.name} is already monitored.`,
                      ),
                    )
                    .then(() => loadZones(accountFilter || null))
                    .catch((e) => toast(`Monitor: ${errMsg(e)}`, true));
                }}
              >
                Monitor
              </button>
              <button
                className="btn xs ghost"
                title="Open in Cloudflare dashboard"
                onClick={() => window.open(`https://dash.cloudflare.com/?to=/:account/${z.zoneId}`, '_blank')}
              >
                <ArrowSquareOut size={12} aria-hidden />
              </button>
            </div>
          </div>
        ))}
      </div>

      <div className="mg-card card mt">
        <h3>
          Traffic{trafficAccountId ? ` · ${labelOf(trafficAccountId)}` : ''}{' '}
          <small style={{ fontWeight: 400 }}>
            <button className="btn xs ghost" disabled={trafficDays === 1} onClick={() => setTrafficDays(1)}>
              24h
            </button>{' '}
            <button className="btn xs ghost" disabled={trafficDays === 7} onClick={() => setTrafficDays(7)}>
              7d
            </button>{' '}
            <button className="btn xs ghost" disabled={trafficDays === 30} onClick={() => setTrafficDays(30)}>
              30d
            </button>
          </small>
        </h3>
        {trafficLoading && <p style={{ color: 'var(--muted)' }}>Loading traffic…</p>}
        {!trafficLoading && !traffic && (
          <p style={{ color: 'var(--muted)' }}>
            {trafficAccountId
              ? 'No traffic yet — sync this account first, then traffic loads here.'
              : 'Connect an account to see edge traffic.'}
          </p>
        )}
        {!trafficLoading && traffic && traffic.length === 0 && (
          <p style={{ color: 'var(--muted)' }}>No traffic data for this range.</p>
        )}
        {!trafficLoading && traffic && traffic.length > 0 && (
          <>
            {trafficStale && (
              <p style={{ color: 'var(--warn)', fontSize: 12 }}>
                Showing cached data — Cloudflare couldn't be reached.
              </p>
            )}
            <table className="rows">
              <tbody>
                {traffic.map((t) => {
                  const name = zones.find((z) => z.zoneId === t.zoneTag)?.name ?? t.zoneTag;
                  return (
                    <tr key={t.zoneTag}>
                      <td>{name}</td>
                      <td className="num">
                        {t.requests.toLocaleString()} req · {t.visits.toLocaleString()} visits ·{' '}
                        {fmtBytes(t.bytes)} · {t.cachedPct}% cached
                      </td>
                    </tr>
                  );
                })}
                <tr>
                  <td>
                    <strong>Total</strong>
                  </td>
                  <td className="num">
                    <strong>
                      {traffic.reduce((a, t) => a + t.requests, 0).toLocaleString()} req ·{' '}
                      {traffic.reduce((a, t) => a + t.visits, 0).toLocaleString()} visits ·{' '}
                      {fmtBytes(traffic.reduce((a, t) => a + t.bytes, 0))}
                    </strong>
                  </td>
                </tr>
              </tbody>
            </table>
          </>
        )}
      </div>
    </>
  );
}
