mod animation;
mod commands;
mod compress;
mod convert;
mod edit;
mod heic;
mod metadata;
mod pdf;
mod pdf_compress;
mod psd;
mod redact;
mod resize;
mod settings;
mod update;

use settings::SettingsStore;
use std::sync::{Arc, Mutex};
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                // The window may be minimized, or hidden by the macOS close button.
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(Mutex::new(SettingsStore::default()))
        .manage(Arc::new(pdf::PdfCache::default()))
        .manage(update::ReadyUpdate::default())
        .setup(|app| {
            // Before the page is drawn, or it would flash with the wrong colors.
            let state = app.state::<Mutex<SettingsStore>>();
            if let Ok(mut store) = state.lock() {
                if let Err(error) = store.load(app.handle()) {
                    eprintln!("{error}");
                }
                settings::apply_theme(app.handle(), &store.0.theme);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                #[cfg(target_os = "macos")]
                if window.label() == "main" {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_platform,
            commands::ensure_conversions_dir,
            commands::list_converted_files,
            commands::delete_converted_file,
            commands::open_path,
            commands::open_converted_file,
            commands::open_conversions_folder,
            convert::convert_image,
            compress::compress_file,
            resize::resize_image,
            edit::edit_preview,
            edit::watermark_preview,
            edit::edit_image,
            metadata::read_metadata,
            metadata::remove_metadata,
            pdf::pdf_page_count,
            pdf::pdf_page_preview,
            pdf::save_pdf,
            commands::image_thumbnail,
            commands::get_settings,
            commands::update_settings,
            commands::get_custom_output_path,
            commands::set_custom_output_path,
            commands::get_side_panel_state,
            commands::set_side_panel_state,
            update::check_update,
            update::download_update,
            update::install_update,
        ])
        .build(tauri::generate_context!())
        .expect("could not start Toolsy")
        .run(|app, event| {
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = event {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
            #[cfg(not(target_os = "macos"))]
            let _ = (app, event);
        })
}
