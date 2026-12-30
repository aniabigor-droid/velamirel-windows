import { useCallback, useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { exportLogs, getLogs } from '../api';

export function Logs() {
  const { t } = useTranslation();
  const [lines, setLines] = useState<string[]>([]);
  const [saved, setSaved] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    setLines(await getLogs());
  }, []);

  useEffect(() => {
    void refresh();
    const id = setInterval(() => void refresh(), 3000);
    return () => clearInterval(id);
  }, [refresh]);

  return (
    <section className="card">
      <h2>{t('logs.title')}</h2>
      <div className="row">
        <button type="button" onClick={() => void refresh()}>{t('common.refresh')}</button>
        <button type="button" onClick={async () => setSaved(await exportLogs())}>
          {t('logs.export')}
        </button>
      </div>
      {saved && <p className="ok">{t('logs.saved')}: {saved}</p>}
      <pre className="log">{lines.length ? lines.join('\n') : t('common.empty')}</pre>
    </section>
  );
}
