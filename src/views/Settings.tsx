// Web Analytics Dev by Don PELY — settings view.
import { useEffect, useState } from 'react';
import { CloudArrowDown, GearSix } from '@phosphor-icons/react';
import { api, errMsg } from '../lib/api';
import type { AppInfo, CollectorStatus, Settings } from '../lib/types';
import { fmtTime } from '../components/charts';

export default function SettingsView({
  settings,
  status,
  info,
  onChanged,
  toast,
}: {
  settings: Settings;
  status: CollectorStatus;
  info: AppInfo;
  onChanged: () => void;
  toast: (msg: string, isError?: boolean) => void;
}) {
  const [port, setPort] = useState(settings.collectorPort);
  const [collectorOn, setCollectorOn] = useState(settings.collectorEnabled);
  const [remoteUrl, setRemoteUrl] = useState(settings.remoteUrl);
  const [remoteToken, setRemoteToken] = useState(settings.remoteToken);
  const [syncing, setSyncing] = useState(false);

  // Re-sync the form when settings reload (e.g. after save elsewhere).
  useEffect(() => {
    setPort(settings.collectorPort);
    setCollectorOn(settings.collectorEnabled);
    setRemoteUrl(settings.remoteUrl);
    setRemoteToken(settings.remoteToken);
  }, [settings]);

  return (
    <>
      <div className="view-title">
        <h2>
          <GearSix size={18} aria-hidden /> Settings
        </h2>
      </div>
      <div className="grid two">
        <div className="mg-card card">
          <h3>Notifications</h3>
          <div className="switch-row">
            <span>Desktop alerts when a site goes down</span>
            <label className="mg-switch">
              <input
                type="checkbox"
                aria-label="Desktop alerts when a site goes down"
                defaultChecked={settings.notificationsEnabled}
                onChange={(e) =>
                  api
                    .saveSettings({ notificationsEnabled: e.target.checked })
                    .then(onChanged)
                    .catch((err) => toast(`Save settings: ${errMsg(err)}`, true))
                }
              />
              <i />
            </label>
          </div>
          <div className="switch-row">
            <span>Also notify on recovery</span>
            <label className="mg-switch">
              <input
                type="checkbox"
                aria-label="Also notify on recovery"
                defaultChecked={settings.notifyOnRecovery}
                onChange={(e) =>
                  api
                    .saveSettings({ notifyOnRecovery: e.target.checked })
                    .then(onChanged)
                    .catch((err) => toast(`Save settings: ${errMsg(err)}`, true))
                }
              />
              <i />
            </label>
          </div>
          <div style={{ marginTop: 12 }}>
            <button
              className="btn ghost"
              onClick={() =>
                api.testNotification().catch((e) => toast(`Test notification: ${errMsg(e)}`, true))
              }
            >
              Send test notification
            </button>
          </div>
        </div>
        <div className="mg-card card">
          <h3>Local collector</h3>
          <div className="switch-row">
            <span className="status-line">
              <span className={`status-dot ${status.running ? 'up' : 'down'}`} aria-hidden />
              Collector server{' '}
              {status.running ? `running on port ${status.port}` : 'stopped'}
            </span>
            <label className="mg-switch">
              <input
                type="checkbox"
                aria-label="Collector server enabled"
                checked={collectorOn}
                onChange={(e) => setCollectorOn(e.target.checked)}
              />
              <i />
            </label>
          </div>
          <div className="form-row" style={{ marginTop: 12 }}>
            <label>
              Port
              <input
                type="number"
                value={port}
                min={1024}
                max={65535}
                onChange={(e) => setPort(Number(e.target.value))}
              />
            </label>
          </div>
          <p style={{ color: 'var(--muted)', fontSize: 12 }}>
            The tracker posts pageviews here. Keep the app running (tray icon) to collect data.
          </p>
          <button
            className="btn ghost"
            onClick={() =>
              api
                .saveSettings({ collectorEnabled: collectorOn, collectorPort: port })
                .then(() => {
                  toast('Collector settings saved.');
                  onChanged();
                })
                .catch((e) => toast(`Save collector: ${errMsg(e)}`, true))
            }
          >
            Save collector settings
          </button>
        </div>
      </div>
      <div className="mg-card card mt">
        <h3>Remote collector (public sites)</h3>
        <p style={{ color: 'var(--muted)', fontSize: 13 }}>
          Run <code>wadev-collector-server</code> on your own server, point your public sites&apos;
          snippet at it, then sync the hits into this app. See the README&apos;s Remote collector
          section for setup.
        </p>
        <div className="form-row">
          <label>
            Server URL
            <input
              placeholder="https://hits.example.com:3416"
              value={remoteUrl}
              onChange={(e) => setRemoteUrl(e.target.value)}
            />
          </label>
          <label>
            Token (WADV_TOKEN)
            <input
              type="password"
              placeholder="shared secret from your server"
              value={remoteToken}
              onChange={(e) => setRemoteToken(e.target.value)}
            />
          </label>
        </div>
        <p style={{ color: 'var(--muted)', fontSize: 12 }}>
          {settings.remoteUrl
            ? `Last sync imported hits through ${fmtTime(settings.remoteLastSync)}.`
            : 'Not configured — syncing is disabled until you save a URL and token.'}
        </p>
        <div style={{ display: 'flex', gap: 8 }}>
          <button
            className="btn ghost"
            onClick={() =>
              api
                .saveSettings({ remoteUrl, remoteToken })
                .then(() => {
                  toast('Remote collector saved.');
                  onChanged();
                })
                .catch((e) => toast(`Save remote: ${errMsg(e)}`, true))
            }
          >
            Save remote settings
          </button>
          <button
            className="btn"
            disabled={syncing || !settings.remoteUrl}
            onClick={() => {
              setSyncing(true);
              toast('Syncing from remote collector…');
              api
                .remoteSync()
                .then((r) => {
                  onChanged();
                  toast(
                    `Synced ${r.imported.toLocaleString()} hits${r.skipped ? ` (${r.skipped} skipped)` : ''}.`,
                    r.imported === 0 && r.skipped > 0,
                  );
                })
                .catch((e) => toast(`Sync failed: ${errMsg(e)}`, true))
                .finally(() => setSyncing(false));
            }}
          >
            {syncing ? (
              'Syncing…'
            ) : (
              <>
                <CloudArrowDown size={14} aria-hidden /> Sync now
              </>
            )}
          </button>
        </div>
      </div>
      <div className="grid two mt">
        <div className="mg-card card">
          <h3>Data</h3>
          <p style={{ color: 'var(--muted)', fontSize: 13 }}>
            Reload the fictional demo sites, or wipe everything and start clean.
          </p>
          <div style={{ display: 'flex', gap: 8 }}>
            <button
              className="btn ghost"
              onClick={() =>
                api
                  .seedDemo()
                  .then(() => {
                    toast('Demo data loaded.');
                    onChanged();
                  })
                  .catch((e) => toast(`Seed demo: ${errMsg(e)}`, true))
              }
            >
              Reload demo data
            </button>
            <button
              className="btn danger"
              onClick={() => {
                if (!confirm('Erase ALL sites, events, monitors and incidents? This cannot be undone.')) return;
                api
                  .resetAll()
                  .then(onChanged)
                  .catch((e) => toast(`Reset data: ${errMsg(e)}`, true));
              }}
            >
              Erase all data
            </button>
          </div>
        </div>
        <div className="mg-card card">
          <h3>About</h3>
          <p>
            <strong>Web Analytics Dev</strong> v{info.version}
            <br />
            <small style={{ color: 'var(--muted)' }}>
              by {info.author} · PolyForm Noncommercial
              <br />
              Tauri desktop app · {info.platform}
            </small>
          </p>
        </div>
      </div>
    </>
  );
}
