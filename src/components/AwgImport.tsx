import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { checkConfPath, importConf, pickConfFile, type ConfKind, type RcKey } from '../api';

export function AwgImport({ onResult }: { onResult: (key: RcKey) => void }) {
  const { t } = useTranslation();
  const [kind, setKind] = useState<ConfKind>('awg');
  const [path, setPath] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  async function pick() {
    setError(null);
    const picked = await pickConfFile();
    if (!picked) return;
    const problem = checkConfPath(picked);
    setPath(picked);
    if (problem) setError(problem);
  }

  async function doImport() {
    if (!path) return;
    // The core validates sections, PrivateKey length and Jc range and returns
    // invalid_argument (-2) with a log entry when the file is malformed.
    onResult((await importConf(path, kind)).message);
  }

  return (
    <section className="card">
      <h2>{t('import.title')}</h2>
      <label>
        {t('import.title')}
        <select value={kind} onChange={(e) => setKind(e.target.value as ConfKind)}>
          <option value="awg">{t('import.awg')}</option>
          <option value="masque">{t('import.masque')}</option>
        </select>
      </label>
      <div className="row">
        <button type="button" onClick={() => void pick()}>{t('common.pick')}</button>
        <span className="mono">{path ?? t('common.none')}</span>
      </div>
      {error && <p className="error">{t(`conf.${error}`)}</p>}
      <p className="hint">I1..I5 · S1..S2 · H1..H4 · Jc/Jmin/Jmax</p>
      <button type="button" className="primary" disabled={!path} onClick={() => void doImport()}>
        {t('buttons.import')}
      </button>
    </section>
  );
}
