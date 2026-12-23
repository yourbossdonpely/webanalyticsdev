// Web Analytics Dev by Don PELY — funnel/conversion tracking view.
import { useEffect, useState } from 'react';
import { Funnel as FunnelIcon, Plus, X } from '@phosphor-icons/react';
import { api, errMsg } from '../lib/api';
import type { Funnel, FunnelReport, FunnelStep, Site } from '../lib/types';

export default function Funnels({
  site,
  sites,
  days,
  toast,
  openModal,
  closeModal,
}: {
  site: string;
  sites: Site[];
  days: number;
  toast: (msg: string, isError?: boolean) => void;
  openModal: (content: React.ReactNode) => void;
  closeModal: () => void;
}) {
  const [funnels, setFunnels] = useState<Funnel[]>([]);
  const [openId, setOpenId] = useState<string | null>(null);
  const [report, setReport] = useState<FunnelReport | null>(null);

  const load = () => {
    api
      .listFunnels(site || null)
      .then(setFunnels)
      .catch((e) => toast(`Load funnels: ${errMsg(e)}`, true));
  };

  useEffect(load, [site]);

  useEffect(() => {
    if (!openId) {
      setReport(null);
      return;
    }
    setReport(null);
    api
      .funnelReport(openId, days)
      .then(setReport)
      .catch((e) => toast(`Load funnel report: ${errMsg(e)}`, true));
  }, [openId, days]);

  const showAdd = () => {
    if (sites.length === 0) {
      toast('Add a site first, then build a funnel for it.', true);
      return;
    }
    let name = '';
    let funnelSite = site || sites[0].domain;
    let steps: FunnelStep[] = [
      { kind: 'page', match: '' },
      { kind: 'event', match: '' },
    ];
    // Re-render the modal body on step edits (simple local state bump).
    let bump = () => {};
    const render = () => {
      openModal(
        <>
          <h2>New funnel</h2>
          <p style={{ color: 'var(--muted)' }}>
            Ordered steps per visit. A visit counts toward a step only after completing all earlier
            ones — in order.
          </p>
          <div className="form-row">
            <label>
              Funnel name
              <input placeholder="Signup flow" onChange={(e) => (name = e.target.value)} />
            </label>
          </div>
          <div className="form-row">
            <label>
              Site
              <select defaultValue={funnelSite} onChange={(e) => (funnelSite = e.target.value)}>
                {sites.map((s) => (
                  <option key={s.id} value={s.domain}>
                    {s.name}
                  </option>
                ))}
              </select>
            </label>
          </div>
          {steps.map((s, i) => (
            <div className="form-row" key={i}>
              <label style={{ flex: '0 0 110px', minWidth: 110 }}>
                {i === 0 ? 'Step 1' : `Step ${i + 1}`}
                <select
                  value={s.kind}
                  onChange={(e) => {
                    steps[i] = { ...s, kind: e.target.value as FunnelStep['kind'] };
                    bump();
                  }}
                >
                  <option value="page">Page</option>
                  <option value="event">Event</option>
                </select>
              </label>
              <label>
                {s.kind === 'page' ? 'Path (query ignored)' : 'Event name'}
                <input
                  defaultValue={s.match}
                  placeholder={s.kind === 'page' ? '/pricing' : 'Signup'}
                  onChange={(e) => {
                    steps[i] = { ...s, match: e.target.value };
                  }}
                />
              </label>
              {steps.length > 2 && (
                <button
                  className="btn xs danger"
                  aria-label={`Remove step ${i + 1}`}
                  title="Remove step"
                  style={{ alignSelf: 'flex-end' }}
                  onClick={() => {
                    steps = steps.filter((_, j) => j !== i);
                    bump();
                  }}
                >
                  <X size={12} aria-hidden />
                </button>
              )}
            </div>
          ))}
          {steps.length < 8 && (
            <button
              className="btn xs ghost"
              onClick={() => {
                steps = [...steps, { kind: 'page', match: '' }];
                bump();
              }}
            >
              <Plus size={12} aria-hidden /> Add step
            </button>
          )}
          <div className="modal-actions">
            <button className="btn ghost" onClick={closeModal}>
              Cancel
            </button>
            <button
              className="btn"
              onClick={() => {
                api
                  .addFunnel(funnelSite, name, steps)
                  .then((f) => {
                    closeModal();
                    toast(`Funnel “${f.name}” created.`);
                    load();
                    setOpenId(f.id);
                  })
                  .catch((e) => toast(`Add funnel: ${errMsg(e)}`, true));
              }}
            >
              Create funnel
            </button>
          </div>
        </>,
      );
    };
    bump = render;
    render();
  };

  return (
    <>
      <div className="view-title">
        <h2>
          <FunnelIcon size={18} aria-hidden /> Funnels{' '}
          <small style={{ color: 'var(--muted)', fontWeight: 400 }}>
            · {site || 'all sites'} · last {days} days
          </small>
        </h2>
        <button className="btn" onClick={showAdd}>
          <Plus size={14} aria-hidden /> New funnel
        </button>
      </div>
      <div className="mg-card card">
        <h3>Your funnels</h3>
        {funnels.length === 0 && (
          <p style={{ color: 'var(--muted)' }}>
            No funnels here yet. Track a signup or checkout flow: e.g. <code>/pricing</code> →{' '}
            <code>Signup</code> event → <code>/welcome</code>.
          </p>
        )}
        {funnels.map((f) => (
          <div className="mon" key={f.id}>
            <FunnelIcon size={16} aria-hidden className="row-icon" />
            <div className="mon-info">
              <strong>{f.name}</strong>
              <small>
                {f.site} · {f.steps.length} steps
              </small>
            </div>
            <div style={{ display: 'flex', gap: 6 }}>
              <button className="btn xs ghost" onClick={() => setOpenId(openId === f.id ? null : f.id)}>
                {openId === f.id ? 'Hide' : 'Report'}
              </button>
              <button
                className="btn xs danger"
                aria-label={`Delete funnel ${f.name}`}
                title="Delete funnel"
                onClick={() => {
                  if (confirm(`Delete funnel “${f.name}”?`)) {
                    api
                      .removeFunnel(f.id)
                      .then((list) => {
                        setFunnels(site ? list.filter((x) => x.site === site) : list);
                        if (openId === f.id) setOpenId(null);
                      })
                      .catch((e) => toast(`Remove funnel: ${errMsg(e)}`, true));
                  }
                }}
              >
                <X size={12} aria-hidden />
              </button>
            </div>
          </div>
        ))}
      </div>
      {openId && (
        <div className="mg-card card mt">
          <h3>Conversion report · {funnels.find((f) => f.id === openId)?.name}</h3>
          {!report ? (
            <p style={{ color: 'var(--muted)' }}>Loading…</p>
          ) : (
            <>
              <p style={{ color: 'var(--muted)', fontSize: 13 }}>
                {report.sessions.toLocaleString()} sessions · overall conversion{' '}
                <strong style={{ color: 'var(--text)' }}>{report.overallConversion}%</strong>
              </p>
              <table className="rows">
                <tbody>
                  {report.steps.map((s, i) => {
                    const max = Math.max(report.steps[0]?.count ?? 1, 1);
                    return (
                      <tr key={i}>
                        <td>
                          {i + 1}. {s.label}
                        </td>
                        <td className="bar-cell">
                          <div className="bar" style={{ width: `${Math.round((s.count / max) * 100)}%` }} />
                        </td>
                        <td className="num">
                          {s.count.toLocaleString()} · {s.pctOfFirst}% of start
                          {i > 0 && ` · ${s.pctOfPrev}% of prev`}
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </>
          )}
        </div>
      )}
    </>
  );
}
