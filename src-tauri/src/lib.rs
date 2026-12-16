use serde::Serialize;
use sysinfo::{ProcessesToUpdate, System};
use rightkit_app_icon::{AppIcons, IconConfig};
use std::sync::Arc;
use tauri::Manager;

#[derive(Serialize)]
struct RunningProcess {
    name: String,
    executable: Option<String>,
}

#[tauri::command]
fn list_running_processes() -> Vec<RunningProcess> {
    let mut system = System::new();

    system.refresh_processes(ProcessesToUpdate::All, true);

    let mut processes: Vec<RunningProcess> = system
        .processes()
        .values()
        .map(|process| RunningProcess {
            name: process.name().to_string_lossy().into_owned(),
            executable: process
                .exe()
                .map(|path| path.to_string_lossy().into_owned()),
        })
        .collect();

    processes.sort_by(|a, b| {
        a.name.to_lowercase().cmp(&b.name.to_lowercase())
    });

    processes
}
#[tauri::command]
async fn get_process_icon(
    app: tauri::AppHandle,
    process_name: String,
    executable: Option<String>,
) -> Option<String> {
    let icons = app.state::<Arc<AppIcons>>().inner().clone();

    tauri::async_runtime::spawn_blocking(move || {
        icons.data_url(&process_name, executable.as_deref())
    })
    .await
    .ok()
    .flatten()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let icon_cache_dir = app.path().app_cache_dir()?;
            let icons = AppIcons::new(IconConfig::new(Some(icon_cache_dir)));

            app.manage(Arc::new(icons));

            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_running_processes,
            get_process_icon
        ])
        .run(tauri::generate_context!())
        .expect("error while building tauri application");
}