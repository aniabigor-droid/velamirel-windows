import { useTranslation } from 'react-i18next';
import type { RunMode } from '../api';

const MODES: RunMode[] = ['dpi', 'hybrid', 'warp_awg', 'warp_masque'];

interface Props {
  value: RunMode;
  running: boolean;
  onChange: (mode: RunMode) => void;
}

export function ModeSelector({ value, running, onChange }: Props) {
  const { t } = useTranslation();
  return (
    <fieldset className="card" disabled={running}>
      <legend>{t('title')}</legend>
      <div className="segmented" role="radiogroup">
        {MODES.map((m) => (
          <button
            key={m}
            type="button"
            role="radio"
            aria-checked={value === m}
            className={value === m ? 'seg active' : 'seg'}
            onClick={() => onChange(m)}
          >
            {t(`modes.${m}`)}
          </button>
        ))}
      </div>
      <p className="hint">{t(`hints.${value}`)}</p>
    </fieldset>
  );
}
