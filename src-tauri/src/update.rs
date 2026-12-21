use std::{sync::Mutex, time::Duration};
use tauri::{ipc::Channel, AppHandle, State};
use tauri_plugin_updater::{Update, UpdaterExt};

/// Update whose signature was already verified, waiting for the user to restart.
#[derive(Default)]
pub struct ReadyUpdate(Mutex<Option<(Update, Vec<u8>)>>);

async fn find_update(app: &AppHandle) -> Result<Option<Update>, String> {
    // Development builds always have the lowest version.
    if cfg!(debug_assertions) {
        return Ok(None);
    }
    let failed = |error| format!("updateCheckFailed: {error}");
    app.updater_builder()
        .timeout(Duration::from_secs(20))
        // Also for the download, which has no other limit and could hang forever.
        .configure_client(|client| client.read_timeout(Duration::from_secs(30)))
        .build()
        .map_err(failed)?
        .check()
        .await
        .map_err(failed)
}

/// New version, if there is one.
#[tauri::command]
pub async fn check_update(app: AppHandle) -> Result<Option<String>, String> {
    Ok(find_update(&app).await?.map(|update| update.version))
}

/// Downloads the update without installing it. `on_progress` receives numbers from 0 to 1.
#[tauri::command]
pub async fn download_update(
    app: AppHandle,
    ready: State<'_, ReadyUpdate>,
    on_progress: Channel<f64>,
) -> Result<Option<String>, String> {
    // Again, because the files of an older version may have been replaced since the last check.
    let Some(update) = find_update(&app).await? else {
        return Ok(None);
    };
    let (mut done, mut percent) = (0, 0);
    let bytes = update
        .download(
            |length, total| {
                done += length as u64;
                let total = total.unwrap_or_default().max(done).max(1);
                if done * 100 / total > percent {
                    percent = done * 100 / total;
                    let _ = on_progress.send(percent as f64 / 100.0);
                }
            },
            || (),
        )
        .await
        .map_err(|e| format!("updateDownloadFailed: {e}"))?;
    let version = update.version.clone();
    *ready.0.lock().map_err(|_| "interrupted")? = Some((update, bytes));
    Ok(Some(version))
}

/// Replaces the app and starts the new version.
#[tauri::command]
pub async fn install_update(app: AppHandle, ready: State<'_, ReadyUpdate>) -> Result<(), String> {
    let (update, bytes) = ready
        .0
        .lock()
        .map_err(|_| "interrupted")?
        .clone()
        .ok_or("updateInstallFailed")?;
    // On Windows the installer closes the app here.
    tauri::async_runtime::spawn_blocking(move || update.install(bytes))
        .await
        .map_err(|e| format!("interrupted: {e}"))?
        .map_err(|e| format!("updateInstallFailed: {e}"))?;
    app.request_restart();
    Ok(())
}
