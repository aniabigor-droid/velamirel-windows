import { invoke } from '@tauri-apps/api/core';

export interface CoreStatus {
  mode: 'dpi' | 'hybrid' | 'warp_awg' | 'warp_masque';
  dpiPort: number;
  wintunLuid: number;
  uptime: number;
}

export interface TestResult {
  dpiLatency: number | null;
  warpLatency: number | null;
}

export interface DnsConfig {
  mode: 'doh' | 'dot' | 'udp';
  server: string;
  youtubeGgc: boolean;
}

export interface TelegramConfig {
  enabled: boolean;
  port: number;
}

export interface AppSettings {
  autostart: boolean;
  trayMinimize: boolean;
  killSwitch: boolean;
}

// Core API
export const getCoreStatus = () => invoke<CoreStatus>('get_core_status');
export const startMode = (mode: string) => invoke<number>('start_mode', { mode });
export const stop = () => invoke<number>('stop');
export const testNetwork = () => invoke<TestResult>('test_network');

// DNS API
export const getDnsConfig = () => invoke<DnsConfig>('get_dns_config');
export const setDnsConfig = (config: DnsConfig) => invoke<number>('set_dns_config', { config });

// AWG/MASQUE Import
export const importAwgConf = (path: string) => invoke<number>('import_awg_conf', { path });
export const importMasqueConf = (path: string) => invoke<number>('import_masque_conf', { path });

// Telegram
export const getTelegramConfig = () => invoke<TelegramConfig>('get_telegram_config');
export const setTelegramConfig = (config: TelegramConfig) => invoke<number>('set_telegram_config', { config });

// Logs
export const getLogs = () => invoke<string>('get_logs');
export const exportLogs = (path: string) => invoke<number>('export_logs', { path });

// Settings
export const getAppSettings = () => invoke<AppSettings>('get_app_settings');
export const setAppSettings = (settings: AppSettings) => invoke<number>('set_app_settings', { settings });
