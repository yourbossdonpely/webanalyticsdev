// Web Analytics Dev by Don PELY — typed Tauri command wrappers.
import { invoke } from '@tauri-apps/api/core';
import type {
  AnalyticsFilter, AppInfo, CfAccountView, CfBulkResult, CfImportOutcome, CfSyncResult, CfTrafficResult,
  CfZoneView, CheckRow, CollectorStatus, DashboardData, ExportResult, Funnel, FunnelReport, FunnelStep,
  Incident, Monitor, MonitorPatch, MonitorStats, RealtimeData, Settings, SettingsPatch, Site, SyncResult,
} from './types';

export const api = {
  listSites: () => invoke<Site[]>('sites_list'),
  addSite: (domain: string, name: string, timezone = 'UTC') =>
    invoke<Site>('sites_add', { domain, name, timezone }),
  removeSite: (id: string) => invoke<Site[]>('sites_remove', { id }),
  snippet: (domain: string) => invoke<string>('sites_snippet', { domain }),
  remoteSnippet: (domain: string) => invoke<string>('sites_snippet_remote', { domain }),
  remoteSync: () => invoke<SyncResult>('remote_sync'),

  query: (site: string | null, days: number, filter: AnalyticsFilter | null) =>
    invoke<DashboardData>('analytics_query', { site, days, filter }),
  realtime: () => invoke<RealtimeData>('analytics_realtime'),
  exportCsv: (site: string | null, days: number, filter: AnalyticsFilter | null, granularity: string) =>
    invoke<ExportResult>('export_csv', { site, days, filter, granularity }),
  listFunnels: (site: string | null) => invoke<Funnel[]>('funnels_list', { site }),
  addFunnel: (site: string, name: string, steps: FunnelStep[]) =>
    invoke<Funnel>('funnels_add', { site, name, steps }),
  removeFunnel: (id: string) => invoke<Funnel[]>('funnels_remove', { id }),
  funnelReport: (id: string, days: number) => invoke<FunnelReport>('funnel_report', { id, days }),

  listMonitors: () => invoke<Monitor[]>('monitors_list'),
  addMonitor: (name: string, url: string, intervalSec: number, timeoutMs: number) =>
    invoke<Monitor>('monitors_add', { name, url, intervalSec, timeoutMs }),
  updateMonitor: (id: string, patch: MonitorPatch) =>
    invoke<Monitor>('monitors_update', { id, patch }),
  removeMonitor: (id: string) => invoke<Monitor[]>('monitors_remove', { id }),
  checkNow: (id: string | null) => invoke<boolean>('monitors_check', { id }),
  monitorStats: (hours: number) => invoke<MonitorStats[]>('monitors_stats', { hours }),
  monitorChecks: (monitorId: string | null, hours: number) =>
    invoke<CheckRow[]>('monitors_checks', { monitorId, hours }),
  listIncidents: () => invoke<Incident[]>('incidents_list'),

  listCfAccounts: () => invoke<CfAccountView[]>('cf_accounts_list'),
  saveCfAccount: (label: string, token: string) =>
    invoke<CfAccountView>('cf_account_save', { label, token }),
  removeCfAccount: (id: string) => invoke<boolean>('cf_account_remove', { id }),
  renameCfAccount: (id: string, label: string) =>
    invoke<CfAccountView>('cf_account_rename', { id, label }),
  retokenCfAccount: (id: string, token: string) =>
    invoke<CfAccountView>('cf_account_retoken', { id, token }),
  testCfAccount: (id: string) => invoke<boolean>('cf_account_test', { id }),
  listCfZones: (accountId: string | null) => invoke<CfZoneView[]>('cf_zones_list', { accountId }),
  syncCfZones: (accountId: string) => invoke<CfSyncResult>('cf_zones_sync', { accountId }),
  importCfZoneSite: (zoneId: string) => invoke<CfImportOutcome>('cf_zone_import_site', { zoneId }),
  importCfZoneMonitor: (zoneId: string) => invoke<CfImportOutcome>('cf_zone_import_monitor', { zoneId }),
  importCfZones: (zoneIds: string[], kind: string) =>
    invoke<CfBulkResult>('cf_zones_import', { zoneIds, kind }),
  cfTraffic: (accountId: string, days: number) =>
    invoke<CfTrafficResult>('cf_traffic', { accountId, days }),

  getSettings: () => invoke<Settings>('settings_get'),
  saveSettings: (patch: SettingsPatch) => invoke<Settings>('settings_save', { patch }),
  testNotification: () => invoke<boolean>('notify_test'),
  collectorStatus: () => invoke<CollectorStatus>('collector_status'),
  seedDemo: () => invoke<boolean>('demo_seed'),
  resetAll: () => invoke<boolean>('data_reset'),
  appInfo: () => invoke<AppInfo>('app_info'),
};

export function errMsg(err: unknown): string {
  return typeof err === 'string' ? err : err instanceof Error ? err.message : 'Request failed.';
}
