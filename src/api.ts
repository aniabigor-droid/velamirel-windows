import { invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';

/** Modes reported by the core; "off" means nothing is running. */
export type Mode = 'off' | 'dpi' | 'hybrid' | 'warp_awg' | 'warp_masque';
export type RunMode = Exclude<Mode, 'off'>;
export type ConfKind = 'awg' | 'masque';

/** Stable ABI keys (core::rc_message). Localized by the UI. */
export type RcKey =
  | 'ok' | 'engine_error' | 'invalid_argument'
  | 'already_running' | 'elevation_required' | 'masque_pending' | 'unknown_error';

export interface OpResult { rc: number; message: RcKey }

/** Shape of the JSON returned by vela_get_status / get_status. */
export interface CoreStatus {
  mode: Mode;
  dpiPort: number;
  wintunLuid: number;
  core: Record<string, unknown>;
  dpi: Record<string, unknown>;
  tun: Record<string, unknown>;
}

const RC_KEYS: Record<number, RcKey> = {
  0: 'ok',
  [-1]: 'engine_error',
  [-2]: 'invalid_argument',
  [-3]: 'already_running',
  [-4]: 'elevation_required',
  [-5]: 'masque_pending',
};

export function rcKey(rc: number): RcKey {
  return RC_KEYS[rc] ?? 'unknown_error';
}

/** The core returns JSON as a string; parse it strictly, never swallow errors. */
export async function getStatus(): Promise<CoreStatus> {
  const raw = await invoke<string>('get_status');
  const v = JSON.parse(raw) as Partial<CoreStatus>;
  return {
    mode: (v.mode ?? 'off') as Mode,
    dpiPort: Number(v.dpiPort ?? 0),
    wintunLuid: Number(v.wintunLuid ?? 0),
    core: v.core ?? {},
    dpi: v.dpi ?? {},
    tun: v.tun ?? {},
  };
}

export const startMode = (mode: RunMode, systemProxy: boolean) =>
  invoke<OpResult>('start_mode', { mode, systemProxy });

export const stop = () => invoke<OpResult>('stop');
export const testNetwork = () => invoke<OpResult>('test_network');

export const importConf = (path: string, kind: ConfKind) =>
  invoke<OpResult>('import_conf', { path, kind });

export const setDnsMode = (mode: string) =>
  invoke<OpResult>('set_dns_mode', { mode });

export const setSystemProxy = (enabled: boolean) =>
  invoke<string>('set_system_proxy', { enabled });

export const setKillSwitch = (enabled: boolean) =>
  invoke<string>('set_kill_switch', { enabled });

export const setCloseToTray = (enabled: boolean) =>
  invoke<boolean>('set_close_to_tray', { enabled });

export const setAutostart = (enabled: boolean) =>
  invoke<boolean>('set_autostart', { enabled });

export const getAutostart = () => invoke<boolean>('get_autostart');

/** Core writes the file into Downloads and returns the path. */
export const exportLogs = () => invoke<string>('export_logs');

export async function getLogs(): Promise<string[]> {
  const raw = await invoke<string>('get_logs');
  const v = JSON.parse(raw) as { logs?: string[] };
  return v.logs ?? [];
}

/** Native .conf picker (tauri-plugin-dialog). */
export async function pickConfFile(): Promise<string | null> {
  const picked = await open({
    multiple: false,
    directory: false,
    filters: [{ name: 'WireGuard / AmneziaWG', extensions: ['conf'] }],
  });
  return typeof picked === 'string' ? picked : null;
}

/**
 * Cheap client-side guard before hitting the core. The core re-validates the
 * file contents (sections, 32-byte base64 PrivateKey, Jc <= 16) and returns
 * invalid_argument on failure - this only catches obvious mistakes early.
 */
export function checkConfPath(path: string): 'conf_bad_extension' | null {
  return path.toLowerCase().endsWith('.conf') ? null : 'conf_bad_extension';
}

export function tgProxyLink(host: string, port: number, secret: string): string {
  const p = new URLSearchParams({ server: host, port: String(port), secret });
  return `tg://proxy?${p.toString()}`;
}
