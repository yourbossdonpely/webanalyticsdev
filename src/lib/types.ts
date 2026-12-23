// Web Analytics Dev by Don PELY — shared frontend types (mirror the Rust serde models).

export interface Site {
  id: string;
  domain: string;
  name: string;
  timezone: string;
  createdAt: number;
}

export interface Monitor {
  id: string;
  name: string;
  url: string;
  intervalSec: number;
  timeoutMs: number;
  expectStatus: number;
  enabled: boolean;
  status: 'up' | 'down' | 'unknown';
  lastCheckAt: number | null;
  lastLatencyMs: number | null;
  lastPingMs: number | null;
  lastError: string | null;
  consecutiveFails: number;
  createdAt: number;
}

export interface MonitorPatch {
  name?: string;
  url?: string;
  intervalSec?: number;
  timeoutMs?: number;
  expectStatus?: number;
  enabled?: boolean;
}

export interface Incident {
  id: string;
  monitorId: string;
  name: string;
  url: string;
  error: string;
  startedAt: number;
  resolvedAt: number | null;
  notifiedDown: boolean;
  notifiedUp: boolean;
}

export interface CheckRow {
  t: number;
  monitorId: string;
  ok: boolean;
  status: number | null;
  latencyMs: number | null;
  pingMs: number | null;
  error: string | null;
}

export interface MonitorStats {
  id: string;
  checks: number;
  up: number;
  uptimePct: number | null;
  p50Ms: number | null;
}

export interface Settings {
  collectorPort: number;
  collectorEnabled: boolean;
  notificationsEnabled: boolean;
  notifyOnRecovery: boolean;
  theme: string;
  demoSeeded: boolean;
  onboarded: boolean;
  remoteUrl: string;
  remoteToken: string;
  remoteLastSync: number;
}

export interface SettingsPatch {
  collectorPort?: number;
  collectorEnabled?: boolean;
  notificationsEnabled?: boolean;
  notifyOnRecovery?: boolean;
  theme?: string;
  onboarded?: boolean;
  remoteUrl?: string;
  remoteToken?: string;
  remoteLastSync?: number;
}

export interface SyncResult {
  imported: number;
  skipped: number;
  latest: number;
}

export interface CountRow {
  name: string;
  count: number;
}

export interface DayPoint {
  date: string;
  visitors: number;
  pageviews: number;
  events: number;
}

export interface Totals {
  visitors: number;
  sessions: number;
  pageviews: number;
  events: number;
  visitorsChange: number;
  sessionsChange: number;
  pageviewsChange: number;
  eventsChange: number;
}

export interface DashboardData {
  totals: Totals;
  timeseries: DayPoint[];
  heatmap: number[][];
  pages: CountRow[];
  sources: CountRow[];
  mediums: CountRow[];
  campaigns: CountRow[];
  customEvents: CountRow[];
  devices: CountRow[];
  browsers: CountRow[];
  countries: CountRow[];
}

export interface RecentHit {
  t: number;
  site: string;
  path: string;
  kind: string;
  name: string;
  country: string;
  device: string;
  browser: string;
}

export interface RealtimeData {
  total: number;
  bySite: CountRow[];
  recent: RecentHit[];
}

export interface CollectorStatus {
  running: boolean;
  port: number | null;
}

export interface AppInfo {
  name: string;
  version: string;
  author: string;
  platform: string;
}

export interface AnalyticsFilter {
  field: string;
  value: string;
}

export interface ExportResult {
  filename: string;
  csv: string;
  rows: number;
  total: number;
  truncated: boolean;
}

export interface MonitorsUpdated {
  monitors: Monitor[];
  incidents: Incident[];
}

export interface CfAccountView {
  id: string;
  label: string;
  tokenHint: string;
  accountId: string | null;
  addedAt: number;
  lastStatus: string;
  lastError: string | null;
  lastSyncAt: number | null;
}

export interface CfZoneView {
  id: string;
  accountId: string;
  zoneId: string;
  name: string;
  status: string;
  paused: boolean;
  plan: string;
  nameServers: string[];
  sslMode: string | null;
  developmentMode: boolean;
  syncedAt: number;
  siteId: string | null;
  monitorId: string | null;
}

export interface CfSyncResult {
  imported: number;
  updated: number;
  removed: number;
  truncated: boolean;
}

export interface CfImportOutcome {
  targetId: string;
  created: boolean;
}

export interface CfBulkResult {
  created: number;
  reused: number;
  failed: string[];
}

export interface CfTraffic {
  zoneTag: string;
  requests: number;
  visits: number;
  bytes: number;
  cachedPct: number;
}

export interface CfTrafficResult {
  traffic: CfTraffic[];
  stale: boolean;
}

export interface FunnelStep {
  kind: 'page' | 'event';
  match: string;
}

export interface Funnel {
  id: string;
  site: string;
  name: string;
  steps: FunnelStep[];
  createdAt: number;
}

export interface FunnelStepStat {
  label: string;
  count: number;
  pctOfFirst: number;
  pctOfPrev: number;
}

export interface FunnelReport {
  sessions: number;
  steps: FunnelStepStat[];
  overallConversion: number;
}
