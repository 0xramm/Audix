mod audio;
mod net;
mod notify;
mod tailscale;

use net::Core;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, State, WindowEvent};

type C<'a> = State<'a, Arc<Core>>;

pub fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn quit(app: &AppHandle) {
    // Tell the peer, so they aren't left in a dead call/stream.
    let core = app.state::<Arc<Core>>();
    core.hangup();
    core.stop_stream();
    app.exit(0);
}

#[tauri::command]
async fn list_apps() -> Result<Vec<audio::AudioApp>, String> {
    // COM work off the (STA) main thread.
    std::thread::spawn(|| audio::list_apps().map_err(|e| e.to_string())).join().unwrap()
}

#[tauri::command]
async fn tailscale_status() -> Result<tailscale::Status, String> {
    tailscale::status()
}

#[tauri::command]
async fn ping_peer(ip: String) -> Result<String, String> {
    tailscale::ping(&ip)
}

#[tauri::command]
fn call(core: C, peer: String) -> Result<(), String> {
    core.call(net::parse_peer(&peer)?)
}

#[tauri::command]
fn accept(core: C) -> Result<(), String> {
    core.accept()
}

#[tauri::command]
fn hangup(core: C) {
    core.hangup()
}

#[tauri::command]
fn stream_app(core: C, peer: String, pid: u32, name: String) -> Result<(), String> {
    core.stream_app(net::parse_peer(&peer)?, pid, name)
}

#[tauri::command]
fn ptt_start(core: C, peer: String) -> Result<(), String> {
    core.ptt_start(net::parse_peer(&peer)?)
}

#[tauri::command]
async fn ptt_stop(core: State<'_, Arc<Core>>) -> Result<(), ()> {
    core.ptt_stop(); // sleeps briefly; keep it off the main thread
    Ok(())
}

#[tauri::command]
fn stop_stream(core: C) {
    core.stop_stream()
}

#[tauri::command]
fn set_muted(core: C, muted: bool) {
    core.set_muted(muted)
}

#[tauri::command]
fn set_deafened(core: C, on: bool) {
    core.set_deafened(on)
}

#[tauri::command]
fn set_volume(core: C, stream: String, value: f32) -> Result<(), String> {
    core.set_volume(&stream, value)
}

#[tauri::command]
async fn list_devices(input: bool) -> Result<Vec<audio::AudioDevice>, String> {
    std::thread::spawn(move || audio::list_devices(input).map_err(|e| e.to_string())).join().unwrap()
}

/// Empty id = Windows default device.
#[tauri::command]
fn set_device(core: C, input: bool, id: String) {
    let id = Some(id).filter(|s| !s.is_empty());
    if input { core.set_input_device(id) } else { core.set_output_device(id) }
}

#[tauri::command]
fn set_mic(core: C, gain: f32, auto: bool, denoise: bool) {
    core.set_mic(gain, auto, denoise)
}

/// Hide the window from screen capture / sharing (Zoom, Meet, Discord, OBS) and from the taskbar.
/// The tray icon stays, so the window is still reachable.
#[tauri::command]
fn set_privacy(window: tauri::WebviewWindow, on: bool) -> Result<(), String> {
    notify::set_private(on);
    window.set_content_protected(on).map_err(|e| e.to_string())?;
    window.set_skip_taskbar(on).map_err(|e| e.to_string())
}

/// The privacy popup page asks what to show when it loads.
#[tauri::command]
fn popup_pending() -> Option<notify::Popup> {
    notify::pending()
}

#[tauri::command]
fn popup_hide(app: AppHandle) {
    notify::hide_popup(&app);
}

/// Opens the creator's GitHub page in the default browser (fixed URL, nothing user-supplied).
#[tauri::command]
fn open_github() -> Result<(), String> {
    std::process::Command::new("explorer").arg("https://github.com/0xramm").spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[tauri::command]
fn show_window(app: AppHandle) {
    show_main(&app);
}

#[tauri::command]
fn send_chat(core: C, peer: String, text: String) -> Result<u64, String> {
    core.inner().send_chat(net::parse_peer(&peer)?, text)
}

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const AUTOSTART_FLAG: &str = "--autostart";

/// Start with Windows (per user, HKCU Run). Re-written on every launch so the path follows reinstalls.
#[tauri::command]
fn set_autostart(on: bool) -> Result<(), String> {
    if cfg!(debug_assertions) {
        return Ok(()); // never register a `tauri dev` build to start with Windows
    }
    let key = windows_registry::CURRENT_USER.create(RUN_KEY).map_err(|e| e.to_string())?;
    if on {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        key.set_string("Audix", format!("\"{}\" {AUTOSTART_FLAG}", exe.display())).map_err(|e| e.to_string())
    } else {
        let _ = key.remove_value("Audix"); // already absent is fine
        Ok(())
    }
}

#[tauri::command]
fn stats(core: C) -> net::StatsView {
    core.stats()
}

#[tauri::command]
fn refresh(core: C) {
    core.refresh()
}

/// Installs a newer GitHub release if there is one; the installer closes and restarts the app.
async fn update(app: tauri::AppHandle) -> tauri_plugin_updater::Result<()> {
    use tauri_plugin_updater::UpdaterExt;
    if let Some(u) = app.updater()?.check().await? {
        u.download_and_install(|_, _| {}, || {}).await?;
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    static TOLD_TRAY: AtomicBool = AtomicBool::new(false);
    tauri::Builder::default()
        // Second launch (e.g. Start menu while in tray) just brings the window back.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show_main(app)))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            if let Err(e) = notify::register(app.handle()) {
                eprintln!("toast registration failed: {e}");
            }
            app.manage(Core::start(app.handle().clone())?);
            // ponytail: checks once at launch only (usually sign-in, so never mid-call); add a periodic check if users leave it running for weeks.
            let h = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                if let Err(e) = update(h).await {
                    eprintln!("update check failed: {e}");
                }
            });
            // Launched by Windows at sign-in: stay in the tray, listening for calls. Otherwise show the window.
            if !std::env::args().any(|a| a == AUTOSTART_FLAG) {
                show_main(app.handle());
            }

            let show = MenuItem::with_id(app, "show", "Show Audix", true, None::<&str>)?;
            let quit_i = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("Audix")
                .menu(&Menu::with_items(app, &[&show, &quit_i])?)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, e| match e.id.as_ref() {
                    "show" => show_main(app),
                    "quit" => quit(app),
                    _ => {}
                })
                .on_tray_icon_event(|tray, e| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                        show_main(tray.app_handle());
                    }
                })
                .build(app)?;
            Ok(())
        })
        .on_window_event(|w, e| {
            if let WindowEvent::CloseRequested { api, .. } = e {
                api.prevent_close();
                let _ = w.hide();
                if !TOLD_TRAY.swap(true, Ordering::Relaxed) {
                    notify::info(w.app_handle(), "Audix is still running", "It stays in the tray so you can receive calls. Right-click the tray icon to quit.");
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            list_apps, tailscale_status, ping_peer, call, accept, hangup, stream_app, stop_stream, ptt_start, ptt_stop, set_muted, set_deafened, set_volume, list_devices, set_device, set_mic, set_privacy, set_autostart, popup_pending, popup_hide, show_window, open_github, stats, send_chat, refresh
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
