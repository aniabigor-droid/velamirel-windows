#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![deny(warnings)]

use std::sync::atomic::Ordering;

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Manager, WindowEvent};
use velamirel_windows::{commands, core, proxy, wfp, commands::UiPrefs};

fn show_main(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.set_focus();
    }
}

fn running() -> bool {
    core::with(|c| unsafe {
        let s = core::take_json((c.get_status)(), c.free_string);
        !s.contains("\"mode\":\"off\"")
    })
    .unwrap_or(false)
}

fn shutdown() {
    let _ = proxy::disable_system_proxy();
    if wfp::is_active() {
        wfp::disable_kill_switch();
    }
    let _ = core::with(|c| unsafe { (c.stop)() });
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--minimized"]),
        ))
        .plugin(tauri_plugin_dialog::init())
        .manage(UiPrefs::default())
        .setup(|app| {
            core::load().map_err(|e| -> Box<dyn std::error::Error> { e.into() })?;

            let show = MenuItem::with_id(app, "show", "Показать / Show", true, None::<&str>)?;
            let toggle = MenuItem::with_id(app, "toggle", "Запустить / Остановить", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Выход / Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &toggle, &quit])?;

            TrayIconBuilder::new()
                .icon(app.default_window_icon().expect("bundle icon").clone())
                .tooltip("Vela Mirel")
                .menu(&menu)
                .on_menu_event(|app, ev| match ev.id.as_ref() {
                    "show" => show_main(app),
                    "toggle" => {
                        if running() {
                            shutdown();
                        } else {
                            let _ = core::with(|c| unsafe {
                                let m = std::ffi::CString::new("dpi").expect("literal");
                                (c.start_mode)(m.as_ptr())
                            });
                        }
                    }
                    "quit" => {
                        shutdown();
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, ev| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = ev
                    {
                        show_main(tray.app_handle());
                    }
                })
                .build(app)?;

            if std::env::args().any(|a| a == "--minimized") {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.hide();
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.state::<UiPrefs>().close_to_tray.load(Ordering::SeqCst) {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::start_mode,
            commands::stop,
            commands::get_status,
            commands::test_network,
            commands::import_conf,
            commands::set_dns_mode,
            commands::get_logs,
            commands::export_logs,
            commands::set_kill_switch,
            commands::set_system_proxy,
            commands::set_close_to_tray,
            commands::set_autostart,
            commands::get_autostart
        ])
        .build(tauri::generate_context!())
        .expect("tauri build")
        .run(|_app, event| {
            if let tauri::RunEvent::Exit = event {
                shutdown();
            }
        });
}
