// Theme preference: system default + persisted manual override.
// Logic ported from appbuildtemplate/scaffold/src/lib/theme.ts (DESIGN.md §4).
// Storage key: donpely.theme.mode

export type ThemeMode = 'system' | 'light' | 'dark';
export type ResolvedTheme = 'light' | 'dark';

const KEY = 'donpely.theme.mode';

export function loadMode(): ThemeMode {
  try {
    const v = localStorage.getItem(KEY);
    return v === 'light' || v === 'dark' ? v : 'system';
  } catch {
    return 'system';
  }
}

export function saveMode(m: ThemeMode): void {
  try {
    localStorage.setItem(KEY, m);
  } catch {
    /* storage unavailable (private mode) — session-only theme */
  }
}

export function resolveMode(m: ThemeMode): ResolvedTheme {
  if (m === 'light' || m === 'dark') return m;
  try {
    return window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
  } catch {
    return 'light';
  }
}

export function applyTheme(r: ResolvedTheme): void {
  document.documentElement.dataset.theme = r;
}
