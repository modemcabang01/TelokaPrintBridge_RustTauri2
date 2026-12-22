#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bridge;
mod config;
mod printer;

use tauri::{Manager, tray::TrayIconBuilder, menu::{Menu, MenuItem}};
use tauri_plugin_log::{Target, TargetKind};

fn main() {
    let _ = config::load();
    tauri::Builder::default()
        .plugin(tauri_plugin_log::Builder::new()
            .targets([Target::new(TargetKind::LogDir { file_name: Some("telokaprintbridge".into()) })])
            .build())
        .setup(|app| {
            bridge::start_server();
            let open = MenuItem::with_id(app, "open", "Buka TelokaPrintBridge", true, None::<&str>)?;
            let test = MenuItem::with_id(app, "test", "Test Print", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Keluar", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &test, &quit])?;
            let _tray = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("TelokaPrintBridge - Layanan aktif")
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => if let Some(w) = app.get_webview_window("main") { let _ = w.show(); let _ = w.set_focus(); },
                    "test" => { let _ = printer::test_print(); },
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            config::get_config, config::save_config,
            bridge::get_service_status, bridge::get_logs,
            printer::test_print_command, printer::open_drawer, printer::list_printers
        ])
        .run(tauri::generate_context!())
        .expect("gagal menjalankan TelokaPrintBridge");
}
