import { useCallback, useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import {
  getStatus, startMode, stop, testNetwork,
  type CoreStatus, type RcKey, type RunMode,
} from './api';
import { ModeSelector } from './components/ModeSelector';
import { StatusBar } from './components/StatusBar';
import { DnsSettings } from './components/DnsSettings';
import { AwgImport } from './components/AwgImport';
import { TelegramProxy } from './components/TelegramProxy';
import { Logs } from './components/Logs';
import { Settings } from './components/Settings';

type Tab = 'main' | 'dns' | 'import' | 'telegram' | 'logs' | 'settings';
const TABS: Tab[] = ['main', 'dns', 'import', 'telegram', 'logs', 'settings'];

export default function App() {
  const { t } = useTranslation();
  const [tab, setTab] = useState<Tab>('main');
  const [status, setStatus] = useState<CoreStatus | null>(null);
  const [mode, setMode] = useState<RunMode>('dpi');
  const [busy, setBusy] = useState(false);
  const [toast, setToast] = useState<string | null>(null);
  const [uptime, setUptime] = useState(0);
  const startedAt = useRef<number | null>(null);

  const notify = useCallback((key: RcKey) => setToast(t(`rc.${key}`)), [t]);

  const refresh = useCallback(async () => {
    try {
      const s = await getStatus();
      setStatus(s);
      if (s.mode !== 'off') {
        startedAt.current ??= Date.now();
        setMode(s.mode);
      } else {
        startedAt.current = null;
        setUptime(0);
      }
    } catch (e) {
      setToast(String(e));
    }
  }, []);

  useEffect(() => {
    void refresh();
    const id = setInterval(() => void refresh(), 2000);
    return () => clearInterval(id);
  }, [refresh]);

  useEffect(() => {
    const id = setInterval(() => {
      if (startedAt.current) {
        setUptime(Math.floor((Date.now() - startedAt.current) / 1000));
      }
    }, 1000);
    return () => clearInterval(id);
  }, []);

  useEffect(() => {
    if (!toast) return;
    const id = setTimeout(() => setToast(null), 4000);
    return () => clearTimeout(id);
  }, [toast]);

  const running = status !== null && status.mode !== 'off';

  async function toggle() {
    setBusy(true);
    try {
      if (running) {
        notify((await stop()).message);
        startedAt.current = null;
      } else {
        const r = await startMode(mode, mode === 'dpi');
        notify(r.message);
        if (r.rc === 0) startedAt.current = Date.now();
      }
      await refresh();
    } catch (e) {
      setToast(String(e));
    } finally {
      setBusy(false);
    }
  }

  async function runTest() {
    setBusy(true);
    try {
      notify((await testNetwork()).message);
    } catch (e) {
      setToast(String(e));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="shell">
      <header className="topbar">
        <h1>{t('title')}</h1>
        <nav>
          {TABS.map((x) => (
            <button
              key={x} type="button"
              className={tab === x ? 'tab active' : 'tab'}
              onClick={() => setTab(x)}
            >
              {t(`tabs.${x}`)}
            </button>
          ))}
        </nav>
      </header>

      <StatusBar status={status} uptimeSec={uptime} busy={busy} />

      {tab === 'main' && (
        <>
          <ModeSelector value={mode} running={running} onChange={setMode} />
          <div className="row">
            <button type="button" className="primary big" disabled={busy} onClick={() => void toggle()}>
              {running ? t('buttons.stop') : t('buttons.start')}
            </button>
            <button type="button" disabled={busy} onClick={() => void runTest()}>
              {t('buttons.test')}
            </button>
          </div>
        </>
      )}
      {tab === 'dns' && <DnsSettings onResult={notify} />}
      {tab === 'import' && <AwgImport onResult={notify} />}
      {tab === 'telegram' && <TelegramProxy />}
      {tab === 'logs' && <Logs />}
      {tab === 'settings' && <Settings onError={setToast} />}

      {toast && <div className="toast" role="status">{toast}</div>}
    </div>
  );
}
