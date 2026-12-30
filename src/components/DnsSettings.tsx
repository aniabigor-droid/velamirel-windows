import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { setDnsMode, type RcKey } from '../api';

const PROVIDERS = ['cloudflare', 'google', 'quad9', 'adguard', 'custom'];

export function DnsSettings({ onResult }: { onResult: (key: RcKey) => void }) {
  const { t } = useTranslation();
  const [provider, setProvider] = useState('cloudflare');
  const [custom, setCustom] = useState('');

  async function apply() {
    const mode = provider === 'custom' && custom.trim() ? custom.trim() : provider;
    onResult((await setDnsMode(mode)).message);
  }

  return (
    <section className="card">
      <h2>{t('tabs.dns')}</h2>
      <label>
        {t('dns.provider')}
        <select value={provider} onChange={(e) => setProvider(e.target.value)}>
          {PROVIDERS.map((p) => <option key={p} value={p}>{p}</option>)}
        </select>
      </label>
      {provider === 'custom' && (
        <label>
          {t('dns.custom')}
          <input
            value={custom}
            onChange={(e) => setCustom(e.target.value)}
            placeholder="https://dns.example/dns-query"
          />
        </label>
      )}
      <p className="hint">{t('dns.hint')}</p>
      <button type="button" className="primary" onClick={() => void apply()}>
        {t('dns.apply')}
      </button>
    </section>
  );
}
