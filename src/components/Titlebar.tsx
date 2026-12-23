import type { ReactNode } from 'react';

/**
 * Floating pill header (DESIGN.md §8). In this app the flush sidebar occupies
 * the full height, so the traffic lights live in the matching top-left
 * titlebar zone at the top of the sidebar (DESIGN.md §3.1); this pill header
 * sits in the main column on the same top alignment line.
 */
export default function Titlebar({
  title,
  subtitle,
  children,
}: {
  title: string;
  subtitle?: string;
  children?: ReactNode;
}) {
  return (
    <header className="mg-pill-header wapp-header" data-tauri-drag-region>
      <div className="wapp-title" data-tauri-drag-region>
        <h1>{title}</h1>
        {subtitle && <p>{subtitle}</p>}
      </div>
      <div className="wapp-header-actions" data-tauri-drag-region="false">
        {children}
      </div>
    </header>
  );
}
