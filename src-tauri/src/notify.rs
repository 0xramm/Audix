//! Notifications: Windows toasts normally; in privacy mode our own capture-excluded popup window,
//! because Windows draws toasts itself and they can't be hidden from screen capture.
use crate::{net::Core, show_main, tailscale};
use serde::Serialize;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindowBuilder};
use tauri_winrt_notification::{Scenario, Sound, Toast};
use windows::UI::Notifications::ToastNotificationManager;
use windows::core::HSTRING;

const APP_ID: &str = "com.audix.app";
const POPUP: &str = "popup";
const POPUP_W: f64 = 360.0;
const POPUP_H: f64 = 124.0;

static PRIVATE: AtomicBool = AtomicBool::new(false);
/// What the popup window shows; the page reads it on load (it may not exist yet when we notify).
static PENDING: Mutex<Option<Popup>> = Mutex::new(None);

#[derive(Serialize, Clone)]
pub struct Popup {
    /// "call" (Accept / Decline, stays until answered) or "info" (closes itself).
    kind: &'static str,
    title: String,
    body: String,
}

pub fn set_private(on: bool) {
    PRIVATE.store(on, Ordering::Relaxed);
}

pub fn pending() -> Option<Popup> {
    PENDING.lock().unwrap().clone()
}

/// Registers our AppUserModelID so toasts show as "Audix" with our icon, installed or not.
pub fn register(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let dir = app.path().app_local_data_dir()?;
    std::fs::create_dir_all(&dir)?;
    let icon = dir.join("icon.png");
    std::fs::write(&icon, include_bytes!("../icons/128x128.png"))?;
    let key = windows_registry::CURRENT_USER.create(format!(r"SOFTWARE\Classes\AppUserModelId\{APP_ID}"))?;
    key.set_string("DisplayName", "Audix")?;
    key.set_string("IconUri", icon.to_string_lossy())?;
    Ok(())
}

pub fn info(app: &AppHandle, title: &str, body: &str) {
    if PRIVATE.load(Ordering::Relaxed) {
        popup(app, Popup { kind: "info", title: title.into(), body: body.into() });
    } else {
        let _ = Toast::new(APP_ID).title(title).text1(body).sound(None).show();
    }
}

/// The other side ended the call (or it dropped). Never shown to the side that hung up.
pub fn call_ended(app: AppHandle, title: String, body: String) {
    info(&app, &title, &body);
}

/// New chat message toast, only when Audix isn't the focused window. Click opens that chat.
pub fn chat(app: AppHandle, from: SocketAddr, text: String) {
    let focused = app.get_webview_window("main").and_then(|w| w.is_focused().ok()).unwrap_or(false);
    if focused {
        return;
    }
    std::thread::spawn(move || {
        let ip = from.ip().to_string();
        let name = tailscale::name_of(from.ip()).unwrap_or_else(|| ip.clone());
        if PRIVATE.load(Ordering::Relaxed) {
            return popup(&app, Popup { kind: "info", title: name, body: text });
        }
        let a = app.clone();
        let _ = Toast::new(APP_ID)
            .title(&name)
            .text1(&text)
            .sound(Some(Sound::IM))
            .on_activated(move |_| {
                show_main(&a);
                let _ = a.emit("open_chat", ip.clone());
                Ok(())
            })
            .show();
    });
}

/// Ringing toast until answered here, in the app, or the caller hangs up (see `clear`).
pub fn incoming_call(app: AppHandle, from: SocketAddr) {
    std::thread::spawn(move || {
        let name = tailscale::name_of(from.ip()).unwrap_or_else(|| from.ip().to_string());
        let core = app.state::<Arc<Core>>().inner().clone();
        if !core.ringing(from) {
            return; // caller gave up while we looked up the name
        }
        if PRIVATE.load(Ordering::Relaxed) {
            return popup(&app, Popup { kind: "call", title: "Incoming call".into(), body: format!("{name} is calling") });
        }
        let a = app.clone();
        let _ = Toast::new(APP_ID)
            .title("Incoming call")
            .text1(&format!("{name} is calling"))
            .text2(&from.ip().to_string())
            .scenario(Scenario::IncomingCall)
            .add_button("Accept", "accept")
            .add_button("Reject", "reject")
            .on_activated(move |action| {
                match action.as_deref() {
                    Some("accept") => {
                        let _ = core.accept();
                    }
                    Some("reject") => core.hangup(),
                    _ => show_main(&a), // toast body clicked
                }
                Ok(())
            })
            .show();
    });
}

/// Removes our ringing toast (stops the ringtone) and a ringing popup.
pub fn clear(app: &AppHandle) {
    if let Ok(h) = ToastNotificationManager::History() {
        let _ = h.ClearWithId(&HSTRING::from(APP_ID));
    }
    let ringing = PENDING.lock().unwrap().as_ref().is_some_and(|p| p.kind == "call");
    if ringing {
        hide_popup(app);
    }
}

pub fn hide_popup(app: &AppHandle) {
    *PENDING.lock().unwrap() = None;
    if let Some(w) = app.get_webview_window(POPUP) {
        let _ = w.hide();
    }
}

/// Shows the popup in the bottom-right of the primary screen's work area, excluded from capture.
fn popup(app: &AppHandle, p: Popup) {
    *PENDING.lock().unwrap() = Some(p.clone());
    let app2 = app.clone();
    let _ = app.run_on_main_thread(move || {
        let w = match app2.get_webview_window(POPUP) {
            Some(w) => w,
            None => match WebviewWindowBuilder::new(&app2, POPUP, WebviewUrl::App("index.html#popup".into()))
                .title("Audix")
                .inner_size(POPUP_W, POPUP_H)
                .decorations(false)
                .transparent(true)
                .shadow(false)
                .resizable(false)
                .always_on_top(true)
                .skip_taskbar(true)
                .focused(false)
                .visible(false)
                .content_protected(true)
                .build()
            {
                Ok(w) => w,
                Err(e) => return eprintln!("popup window failed: {e}"),
            },
        };
        if let Ok(Some(m)) = w.primary_monitor() {
            let (a, k) = (m.work_area(), m.scale_factor());
            let margin = (12.0 * k) as i32;
            let x = a.position.x + a.size.width as i32 - (POPUP_W * k) as i32 - margin;
            let y = a.position.y + a.size.height as i32 - (POPUP_H * k) as i32 - margin;
            let _ = w.set_position(PhysicalPosition::new(x, y));
        }
        let _ = w.set_content_protected(true);
        let _ = app2.emit_to(POPUP, "popup", p);
        let _ = w.show();
    });
}

/// Local wall-clock time as "13:05", for "ended at" lines.
pub fn local_hhmm() -> String {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!("{:02}:{:02}", t.wHour, t.wMinute)
}
