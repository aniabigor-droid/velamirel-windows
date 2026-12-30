import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import {
  getAutostart, setAutostart, setCloseToTray, setKillSwitch, setSystemProxy,
} from '../api';
import { setLang } from '../i18n';

export function Settings({ onError }: { onError: (message: string) => void }) {
  const { t, i18n } = useTranslation();
  const [auto, setAuto] = useState(false);
  const [tray, setTray] = useState(true);
  const [ks, setKs] = useState(false);
  const [proxy, setProxy] = useState(false);

  useEffect(() => {
    void getAutostart().then(setAuto).catch(() => setAuto(false));
  }, []);

  async function toggleKs(enabled: boolean) {
    try {
      await setKillSwitch(enabled);
      setKs(enabled);
    } catch (e) {
      setKs(false);
      onError(t('err.wfp', { detail: String(e) }));
    }
  }

  return (
    <section className="card">
      <h2>{t('settings.title')}</h2>
      <label className="check">
        <input
          type="checkbox" checked={auto}
          onChange={async (e) => { const v = e.target.checked; await setAutostart(v); setAuto(v); }}
        />
        {t('settings.autostart')}
      </label>
      <label className="check">
        <input
          type="checkbox" checked={tray}
          onChange={async (e) => { const v = e.target.checked; await setCloseToTray(v); setTray(v); }}
        />
        {t('settings.trayMinimize')}
      </label>
      <label className="check">
        <input type="checkbox" checked={ks} onChange={(e) => void toggleKs(e.target.checked)} />
        {t('settings.killSwitch')}
      </label>
      <label className="check">
        <input
          type="checkbox" checked={proxy}
          onChange={async (e) => { const v = e.target.checked; await setSystemProxy(v); setProxy(v); }}
        />
        {t('settings.sysproxy')}
      </label>
      <label>
        {t('settings.lang')}
        <select value={i18n.language} onChange={(e) => setLang(e.target.value as 'ru' | 'en')}>
          <option value="ru">Русский</option>
          <option value="en">English</option>
        </select>
      </label>
    </section>
  );
}
