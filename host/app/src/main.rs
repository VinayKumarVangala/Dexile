//! The DEXILE Host window and tray icon. All logic is in `dexile-core`.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{path::PathBuf, sync::Arc, time::Duration};

use dexile_core::{Config, Host, HostError, Settings, Snapshot, protocol::OpaqueId};
use dexile_platform::Platform;
use serde::Serialize;
use tauri::{
    AppHandle, Manager, RunEvent, State, WindowEvent,
    image::Image,
    menu::{Menu, MenuItem},
    tray::{MouseButton, TrayIconBuilder, TrayIconEvent},
};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
use tokio::sync::RwLock;

/// Empty once the host has shut down.
struct Running(RwLock<Option<Host>>);

type Answer<T = ()> = Result<T, String>;

impl Running {
    async fn with<T>(&self, work: impl FnOnce(&Host) -> Result<T, HostError>) -> Answer<T> {
        match &*self.0.read().await {
            Some(host) => work(host).map_err(|error| error.to_string()),
            None => Err("The host is shutting down".to_owned()),
        }
    }
}

#[derive(Serialize)]
struct View {
    #[serde(flatten)]
    snapshot: Snapshot,
    qr_svg: Option<String>,
}

fn qr_svg(text: &str) -> Option<String> {
    let code = qrcode::QrCode::new(text).ok()?;
    Some(
        code.render::<qrcode::render::svg::Color>()
            .min_dimensions(260, 260)
            .build(),
    )
}

#[tauri::command]
async fn view(host: State<'_, Running>) -> Answer<View> {
    let mut snapshot = host.with(|host| Ok(host.snapshot())).await?;
    let text = snapshot
        .pairing
        .as_mut()
        .map(|pairing| std::mem::take(&mut pairing.qr_text));
    // Without an address the phone could not connect.
    let qr_svg = text
        .filter(|_| !snapshot.addresses.is_empty())
        .and_then(|text| qr_svg(&text));
    Ok(View { snapshot, qr_svg })
}

#[tauri::command]
async fn open_pairing(host: State<'_, Running>) -> Answer {
    host.with(Host::open_pairing).await
}

#[tauri::command]
async fn close_pairing(host: State<'_, Running>) -> Answer {
    host.with(|host| {
        host.close_pairing();
        Ok(())
    })
    .await
}

#[tauri::command]
async fn decide_pairing(host: State<'_, Running>, approved: bool) -> Answer {
    host.with(|host| {
        host.decide_pairing(approved);
        Ok(())
    })
    .await
}

#[tauri::command]
async fn disconnect(host: State<'_, Running>) -> Answer {
    host.with(|host| {
        host.disconnect();
        Ok(())
    })
    .await
}

#[tauri::command]
async fn revoke(host: State<'_, Running>, id: OpaqueId) -> Answer {
    host.with(|host| host.revoke(&id)).await
}

#[tauri::command]
async fn share_files(app: AppHandle, host: State<'_, Running>) -> Answer {
    let picked = app
        .dialog()
        .file()
        .blocking_pick_files()
        .unwrap_or_default();
    let paths = picked
        .into_iter()
        .filter_map(|file| file.into_path().ok())
        .collect();
    host.with(|host| host.share_files(paths)).await
}

#[tauri::command]
async fn stop_sharing(host: State<'_, Running>, id: OpaqueId) -> Answer {
    host.with(|host| {
        host.stop_sharing(&id);
        Ok(())
    })
    .await
}

#[tauri::command]
async fn cancel_transfer(host: State<'_, Running>, id: OpaqueId) -> Answer {
    host.with(|host| host.cancel_transfer(&id)).await
}

#[tauri::command]
async fn pick_folder(app: AppHandle) -> Option<PathBuf> {
    app.dialog()
        .file()
        .blocking_pick_folder()
        .and_then(|folder| folder.into_path().ok())
}

#[tauri::command]
async fn change_settings(host: State<'_, Running>, settings: Settings) -> Answer {
    host.with(|host| host.change_settings(settings)).await
}

#[cfg(windows)]
fn platform() -> Arc<dyn Platform> {
    Arc::new(dexile_windows::Windows)
}

fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// Shows on the tray whether a device is connected, and brings the window
/// forward when a phone waits for approval.
async fn watch(app: AppHandle) {
    let mut was_connected = None;
    let mut was_waiting = false;
    loop {
        let state = app.state::<Running>();
        let Ok(snapshot) = state.with(|host| Ok(host.snapshot())).await else {
            return;
        };
        let connected = snapshot.connected.map(|client| client.name);
        if was_connected.as_ref() != Some(&connected) {
            if let Some(tray) = app.tray_by_id("main") {
                let text = match &connected {
                    Some(name) => format!("DEXILE Host: {name} is connected"),
                    None => "DEXILE Host: no device connected".to_owned(),
                };
                let _ = tray.set_tooltip(Some(text));
                let _ = tray.set_icon(Some(tray_icon(connected.is_some())));
            }
            was_connected = Some(connected);
        }
        let waiting = snapshot
            .pairing
            .is_some_and(|pairing| pairing.attempt.is_some());
        if waiting && !was_waiting {
            show_window(&app);
        }
        was_waiting = waiting;
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}

fn tray_icon(connected: bool) -> Image<'static> {
    if connected {
        tauri::include_image!("icons/connected.png")
    } else {
        tauri::include_image!("icons/icon.png")
    }
}

fn set_up(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let config = Config {
        data_folder: app.path().app_local_data_dir()?,
        default_receive_folder: app.path().download_dir()?.join("DEXILE"),
        port: None,
        loopback_only: false,
    };
    let host = tauri::async_runtime::block_on(async { Host::start(config, platform()) });
    let host = match host {
        Ok(host) => host,
        Err(error) => {
            app.dialog()
                .message(format!("DEXILE Host could not start: {error}."))
                .title("DEXILE Host")
                .kind(MessageDialogKind::Error)
                .blocking_show();
            return Err(error.into());
        }
    };
    app.manage(Running(RwLock::new(Some(host))));

    let open = MenuItem::with_id(app, "open", "Open", true, None::<&str>)?;
    let disconnect = MenuItem::with_id(app, "disconnect", "Disconnect device", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    TrayIconBuilder::with_id("main")
        .icon(tray_icon(false))
        .menu(&Menu::with_items(app, &[&open, &disconnect, &quit])?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show_window(app),
            "disconnect" => {
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    let _ = app
                        .state::<Running>()
                        .with(|host| {
                            host.disconnect();
                            Ok(())
                        })
                        .await;
                });
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                ..
            } = event
            {
                show_window(tray.app_handle());
            }
        })
        .build(app)?;
    tauri::async_runtime::spawn(watch(app.handle().clone()));
    Ok(())
}

fn main() {
    let filter =
        tracing_subscriber::EnvFilter::try_from_env("DEXILE_LOG").unwrap_or_else(|_| "warn".into());
    tracing_subscriber::fmt().with_env_filter(filter).init();

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            show_window(app)
        }))
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            view,
            open_pairing,
            close_pairing,
            decide_pairing,
            disconnect,
            revoke,
            share_files,
            stop_sharing,
            cancel_transfer,
            pick_folder,
            change_settings
        ])
        .on_window_event(|window, event| {
            // Closing the window keeps the host in the tray.
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .setup(set_up)
        .build(tauri::generate_context!())
        .expect("the host window could not be created");
    app.run(|app, event| {
        if let RunEvent::Exit = event
            && let Some(running) = app.try_state::<Running>()
        {
            tauri::async_runtime::block_on(async {
                if let Some(host) = running.0.write().await.take() {
                    host.shut_down().await;
                }
            });
        }
    });
}
