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
