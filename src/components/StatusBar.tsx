import { useTranslation } from 'react-i18next';
import type { CoreStatus } from '../api';

function fmtUptime(sec: number): string {
  const h = Math.floor(sec / 3600);
  const m = Math.floor((sec % 3600) / 60);
  const s = sec % 60;
  return [h, m, s].map((n) => String(n).padStart(2, '0')).join(':');
}

interface Props {
  status: CoreStatus | null;
  uptimeSec: number;
  busy: boolean;
}

export function StatusBar({ status, uptimeSec, busy }: Props) {
  const { t } = useTranslation();
  const on = status !== null && status.mode !== 'off';
  return (
    <div className="card statusbar">
      <span className={on ? 'dot on' : 'dot'} aria-hidden />
      <strong>{on ? t('status.connected') : t('status.disconnected')}</strong>
      <span className="chip">{status && status.mode !== 'off' ? t(`modes.${status.mode}`) : t('status.disconnected')}</span>
      {on && <span className="chip">{t('status.uptime')}: {fmtUptime(uptimeSec)}</span>}
      {status && status.dpiPort > 0 && (
        <span className="chip">{t('status.dpiPort')}: {status.dpiPort}</span>
      )}
      {busy && <span className="chip">{t('common.busy')}</span>}
    </div>
  );
}
