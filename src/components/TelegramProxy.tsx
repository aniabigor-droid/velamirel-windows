import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { tgProxyLink } from '../api';

/**
 * The screen is wired and typed, but raising the proxy is the job of the
 * clean-room `vela-tg` crate (replacement for libmirrlyengine.so). Until it
 * lands we show an explicit "in development" state - never a fake "connected".
 */
export function TelegramProxy() {
  const { t } = useTranslation();
  const [host, setHost] = useState('127.0.0.1');
  const [port, setPort] = useState(1080);
  const [secret, setSecret] = useState('');
  const [copied, setCopied] = useState(false);

  async function copy() {
    await navigator.clipboard.writeText(tgProxyLink(host, port, secret));
    setCopied(true);
    setTimeout(() => setCopied(false), 2000);
  }

  return (
    <section className="card">
      <h2>{t('telegram.title')}</h2>
      <p className="warn">{t('telegram.pending')}</p>
      <label>
        {t('dns.server')}
        <input value={host} onChange={(e) => setHost(e.target.value)} />
      </label>
      <label>
        {t('telegram.port')}
        <input
          type="number" min={1} max={65535} value={port}
          onChange={(e) => setPort(Number(e.target.value))}
        />
      </label>
      <label>
        {t('telegram.link')}
        <input value={secret} onChange={(e) => setSecret(e.target.value)} placeholder="ee…" />
      </label>
      <button type="button" disabled={!secret} onClick={() => void copy()}>
        {t('buttons.copy')}
      </button>
      {copied && <p className="ok">{t('telegram.copied')}</p>}
    </section>
  );
}
