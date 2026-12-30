import i18n from 'i18next';
import { initReactI18next } from 'react-i18next';

const resources = {
  ru: {
    translation: {
      title: 'Vela Mirel',
      modes: {
        dpi: 'DPI',
        hybrid: 'Гибрид',
        warp_awg: 'WARP AWG',
        warp_masque: 'WARP MASQUE'
      },
      buttons: {
        start: 'Запустить',
        stop: 'Остановить',
        test: 'Тест сети',
        import: 'Импортировать',
        export: 'Экспорт',
        copy: 'Скопировать ссылку'
      },
      status: {
        connected: 'Подключено',
        disconnected: 'Отключено',
        uptime: 'Время работы',
        dpiPort: 'DPI порт',
        wintunLuid: 'Wintun LUID'
      },
      tabs: {
        main: 'Главная',
        dns: 'DNS',
        import: 'Импорт',
        telegram: 'Telegram',
        logs: 'Логи',
        settings: 'Настройки'
      },
      dns: {
        mode: 'Режим',
        server: 'Сервер',
        youtubeGgc: 'YouTube GGC',
        doh: 'DoH (DNS over HTTPS)',
        dot: 'DoT (DNS over TLS)',
        udp: 'UDP (классический)'
      },
      import: {
        title: 'Импорт конфигурации',
        awg: 'AmneziaWG / WireGuard (.conf)',
        masque: 'MASQUE (.conf)',
        selectFile: 'Выберите файл',
        success: 'Конфигурация импортирована',
        error: 'Ошибка импорта'
      },
      telegram: {
        title: 'Telegram прокси',
        enabled: 'Включено',
        port: 'Порт',
        link: 'Ссылка для Telegram',
        copied: 'Скопировано в буфер обмена'
      },
      logs: {
        title: 'Логи и диагностика',
        export: 'Экспорт в файл',
        saved: 'Логи сохранены'
      },
      settings: {
        title: 'Настройки приложения',
        autostart: 'Автозапуск при входе в систему',
        trayMinimize: 'Сворачивать в трей при закрытии',
        killSwitch: 'Kill switch (блокировать трафик при обрыве)'
      },
      test: {
        title: 'Тест сети',
        dpi: 'DPI задержка',
        warp: 'WARP задержка',
        ms: 'мс'
      }
    }
  },
  en: {
    translation: {
      title: 'Vela Mirel',
      modes: {
        dpi: 'DPI',
        hybrid: 'Hybrid',
        warp_awg: 'WARP AWG',
        warp_masque: 'WARP MASQUE'
      },
      buttons: {
        start: 'Start',
        stop: 'Stop',
        test: 'Network Test',
        import: 'Import',
        export: 'Export',
        copy: 'Copy Link'
      },
      status: {
        connected: 'Connected',
        disconnected: 'Disconnected',
        uptime: 'Uptime',
        dpiPort: 'DPI Port',
        wintunLuid: 'Wintun LUID'
      },
      tabs: {
        main: 'Main',
        dns: 'DNS',
        import: 'Import',
        telegram: 'Telegram',
        logs: 'Logs',
        settings: 'Settings'
      },
      dns: {
        mode: 'Mode',
        server: 'Server',
        youtubeGgc: 'YouTube GGC',
        doh: 'DoH (DNS over HTTPS)',
        dot: 'DoT (DNS over TLS)',
        udp: 'UDP (classic)'
      },
      import: {
        title: 'Import Configuration',
        awg: 'AmneziaWG / WireGuard (.conf)',
        masque: 'MASQUE (.conf)',
        selectFile: 'Select file',
        success: 'Configuration imported',
        error: 'Import error'
      },
      telegram: {
        title: 'Telegram Proxy',
        enabled: 'Enabled',
        port: 'Port',
        link: 'Telegram Link',
        copied: 'Copied to clipboard'
      },
      logs: {
        title: 'Logs & Diagnostics',
        export: 'Export to file',
        saved: 'Logs saved'
      },
      settings: {
        title: 'Application Settings',
        autostart: 'Autostart on system login',
        trayMinimize: 'Minimize to tray on close',
        killSwitch: 'Kill switch (block traffic on disconnect)'
      },
      test: {
        title: 'Network Test',
        dpi: 'DPI latency',
        warp: 'WARP latency',
        ms: 'ms'
      }
    }
  }
};

// Detect system language
const getSystemLanguage = () => {
  const lang = navigator.language.toLowerCase();
  if (lang.startsWith('ru')) return 'ru';
  return 'en';
};

i18n
  .use(initReactI18next)
  .init({
    resources,
    lng: getSystemLanguage(),
    fallbackLng: 'en',
    interpolation: {
      escapeValue: false
    }
  });

export default i18n;

// Additional keys used by the screens (merged into the bundles above).
i18n.addResourceBundle('ru', 'translation', {
  rc: {
    ok: 'Готово', engine_error: 'Ошибка движка', invalid_argument: 'Неверный параметр',
    already_running: 'Уже запущено', elevation_required: 'Нужны права администратора',
    masque_pending: 'MASQUE в разработке', unknown_error: 'Неизвестная ошибка'
  },
  hints: {
    dpi: 'Локальный SOCKS5 + системный прокси. Без прав администратора.',
    hybrid: 'DPI и WARP одновременно. Требует прав администратора.',
    warp_awg: 'WireGuard/AmneziaWG через Wintun. Требует прав администратора.',
    warp_masque: 'MASQUE поверх HTTP/3. Модуль в разработке.'
  },
  dns: {
    provider: 'Провайдер DoH/DoT', custom: 'Свой DoH URL', apply: 'Применить',
    hint: 'Виртуальный DNS туннеля: 192.0.2.3 / 2001:db8:1111::3'
  },
  telegram: { pending: 'Модуль vela-tg в разработке — прокси пока не поднимается.' },
  settings: { sysproxy: 'Системный прокси Windows', lang: 'Язык' },
  common: { busy: 'Выполняется…', refresh: 'Обновить', none: 'Файл не выбран', pick: 'Выбрать .conf', empty: 'Логов пока нет' },
  conf: { conf_bad_extension: 'Ожидается файл с расширением .conf' },
  err: { wfp: 'Не удалось включить kill switch: {{detail}}' }
}, true, true);

i18n.addResourceBundle('en', 'translation', {
  rc: {
    ok: 'Done', engine_error: 'Engine error', invalid_argument: 'Invalid argument',
    already_running: 'Already running', elevation_required: 'Administrator rights required',
    masque_pending: 'MASQUE in development', unknown_error: 'Unknown error'
  },
  hints: {
    dpi: 'Local SOCKS5 + system proxy. No administrator rights needed.',
    hybrid: 'DPI and WARP together. Requires administrator rights.',
    warp_awg: 'WireGuard/AmneziaWG over Wintun. Requires administrator rights.',
    warp_masque: 'MASQUE over HTTP/3. Module in development.'
  },
  dns: {
    provider: 'DoH/DoT provider', custom: 'Custom DoH URL', apply: 'Apply',
    hint: 'Virtual tunnel DNS: 192.0.2.3 / 2001:db8:1111::3'
  },
  telegram: { pending: 'vela-tg module is in development - the proxy does not start yet.' },
  settings: { sysproxy: 'Windows system proxy', lang: 'Language' },
  common: { busy: 'Working…', refresh: 'Refresh', none: 'No file selected', pick: 'Choose .conf', empty: 'No logs yet' },
  conf: { conf_bad_extension: 'Expected a file with the .conf extension' },
  err: { wfp: 'Could not enable kill switch: {{detail}}' }
}, true, true);

const saved = localStorage.getItem('vela.lang');
if (saved === 'ru' || saved === 'en') void i18n.changeLanguage(saved);

export function setLang(lng: 'ru' | 'en'): void {
  localStorage.setItem('vela.lang', lng);
  void i18n.changeLanguage(lng);
}
