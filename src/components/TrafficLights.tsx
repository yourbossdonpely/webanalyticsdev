import { useEffect, useState } from 'react';
import { getCurrentWindow } from '@tauri-apps/api/window';

/**
 * macOS traffic-light window controls (top-left, close -> minimize -> zoom).
 * Normative contract (DESIGN.md §3): .mg-traffic-group > .mg-traffic-btn
 * modifiers --close/--minimize/--zoom, 46x48 hit area, 14px PNG art with
 * hover glyphs, CSS circle-colour fallback behind the PNGs, ~50% dim when the
 * window is unfocused. Safe no-op in a plain browser (no Tauri window).
 */
function currentWindow() {
  try {
    return getCurrentWindow();
  } catch {
    return null; // plain vite/browser dev: no Tauri window
  }
}

export default function TrafficLights() {
  const [unfocused, setUnfocused] = useState(false);

  useEffect(() => {
    let disposed = false;
    let offTauri: (() => void) | undefined;
    const win = currentWindow();
    if (win && typeof win.onFocusChanged === 'function') {
      try {
        win
          .onFocusChanged(({ payload: focused }) => setUnfocused(!focused))
          .then((off) => {
            if (disposed) off();
            else offTauri = off;
          })
          .catch(() => {
            /* not in Tauri: browser events cover it */
          });
      } catch {
        /* ignore */
      }
    }
    const onBlur = () => setUnfocused(true);
    const onFocus = () => setUnfocused(false);
    window.addEventListener('blur', onBlur);
    window.addEventListener('focus', onFocus);
    return () => {
      disposed = true;
      offTauri?.();
      window.removeEventListener('blur', onBlur);
      window.removeEventListener('focus', onFocus);
    };
  }, []);

  const act = (fn: (w: ReturnType<typeof getCurrentWindow>) => Promise<void>) => () => {
    const win = currentWindow();
    if (!win) return;
    try {
      const p = fn(win);
      if (p && typeof p.catch === 'function') p.catch(() => {});
    } catch {
      /* browser dev: no-op */
    }
  };

  return (
    <div
      className={`mg-traffic-group${unfocused ? ' is-unfocused' : ''}`}
      role="group"
      aria-label="Window controls"
      data-tauri-drag-region="false"
    >
      <button
        type="button"
        className="mg-traffic-btn mg-traffic-btn--close"
        aria-label="Close"
        title="Close"
        data-tauri-drag-region="false"
        onClick={act((w) => w.close())}
      >
        <span className="mg-traffic">
          <img src="/traffic/close.png" alt="" draggable={false} />
          <img className="mg-traffic-hover" src="/traffic/close-hover.png" alt="" draggable={false} />
        </span>
      </button>
      <button
        type="button"
        className="mg-traffic-btn mg-traffic-btn--minimize"
        aria-label="Minimize"
        title="Minimize"
        data-tauri-drag-region="false"
        onClick={act((w) => w.minimize())}
      >
        <span className="mg-traffic">
          <img src="/traffic/minimize.png" alt="" draggable={false} />
          <img
            className="mg-traffic-hover"
            src="/traffic/minimize-hover.png"
            alt=""
            draggable={false}
          />
        </span>
      </button>
      <button
        type="button"
        className="mg-traffic-btn mg-traffic-btn--zoom"
        aria-label="Zoom"
        title="Zoom"
        data-tauri-drag-region="false"
        onClick={act((w) => w.toggleMaximize())}
      >
        <span className="mg-traffic">
          <img src="/traffic/maximize.png" alt="" draggable={false} />
          <img
            className="mg-traffic-hover"
            src="/traffic/maximize-hover.png"
            alt=""
            draggable={false}
          />
        </span>
      </button>
    </div>
  );
}
