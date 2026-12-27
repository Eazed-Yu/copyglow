#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(test)]
mod tests;

use clipboard_rs::{ClipboardHandler, ClipboardWatcher, ClipboardWatcherContext};
use serde::{Deserialize, Serialize};
use std::{sync::Mutex, thread};
use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, PhysicalPosition, State, WindowEvent,
};
use tauri_plugin_store::StoreExt;

const SETTINGS_FILE: &str = "preferences.json";
const SETTINGS_KEY: &str = "feedback";

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Position {
    #[default]
    Top,
    Bottom,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
struct Preferences {
    enabled: bool,
    position: Position,
    duration_ms: u16,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            enabled: true,
            position: Position::Top,
            duration_ms: 1000,
        }
    }
}

impl Preferences {
    fn normalize(mut self) -> Self {
        if !matches!(self.duration_ms, 650 | 1000 | 1600) {
            self.duration_ms = Self::default().duration_ms;
        }
        self
    }
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
enum WatcherStatus {
    Starting,
    Watching,
    #[cfg(target_os = "linux")]
    Wayland,
    Unavailable,
}

#[derive(Clone, Copy, Serialize)]
struct Settings {
    preferences: Preferences,
    watcher: WatcherStatus,
}

struct Desktop {
    settings: Settings,
    hud_ready: bool,
    last_toast: u32,
}

type DesktopState = Mutex<Desktop>;

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
struct Toast {
    id: u32,
    position: Position,
    duration_ms: u16,
}

fn report_watcher(app: &AppHandle, watcher: WatcherStatus) {
    app.state::<DesktopState>().lock().unwrap().settings.watcher = watcher;
    let _ = app.emit_to("settings", "watcher-changed", watcher);
}

fn show_settings(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("settings") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn show_hud(app: &AppHandle, preview: bool) -> Result<(), String> {
    let state = app.state::<DesktopState>();
    let toast = {
        let mut desktop = state.lock().unwrap();
        let preferences = desktop.settings.preferences;
        if !preview && !preferences.enabled {
            return Ok(());
        }
        if !desktop.hud_ready {
            return if preview {
                Err("提示窗口正在加载，请稍后再试。".into())
            } else {
                Ok(())
            };
        }
        desktop.last_toast = desktop.last_toast.wrapping_add(1);
        Toast {
            id: desktop.last_toast,
            position: preferences.position,
            duration_ms: preferences.duration_ms,
        }
    };

    let hud = app.get_webview_window("hud").ok_or("提示窗口不可用。")?;
    let display = hud
        .cursor_position()
        .ok()
        .and_then(|cursor| hud.monitor_from_point(cursor.x, cursor.y).ok().flatten())
        .or_else(|| hud.primary_monitor().ok().flatten());
    if let Some(display) = display {
        let area = display.work_area();
        let scale = display.scale_factor();
        let dimensions = hud.inner_size().map_err(|err| err.to_string())?;
        let current_scale = hud.scale_factor().map_err(|err| err.to_string())?;
        let width = (dimensions.width as f64 * scale / current_scale).round() as i32;
        let height = (dimensions.height as f64 * scale / current_scale).round() as i32;
        let gap = (8.0 * scale).round() as i32;
        let x = area.position.x + ((area.size.width as i32 - width) / 2).max(0);
        let y = area.position.y
            + match toast.position {
                Position::Top => gap,
                Position::Bottom => (area.size.height as i32 - height - gap).max(0),
            };
        hud.set_position(PhysicalPosition::new(x, y))
            .map_err(|err| err.to_string())?;
    }
    hud.show().map_err(|err| err.to_string())?;
    if let Err(err) = hud.emit_to("hud", "show-copy", toast) {
        let _ = hud.hide();
        return Err(err.to_string());
    }
    Ok(())
}

#[tauri::command]
fn get_settings(state: State<'_, DesktopState>) -> Settings {
    state.lock().unwrap().settings
}

#[tauri::command]
fn save_preferences(
    app: AppHandle,
    state: State<'_, DesktopState>,
    preferences: Preferences,
) -> Result<Preferences, String> {
    let preferences = persist_preferences(&app, &state, preferences)?;
    let _ = app
        .state::<CheckMenuItem<tauri::Wry>>()
        .set_checked(preferences.enabled);
    Ok(preferences)
}

fn persist_preferences(
    app: &AppHandle,
    state: &DesktopState,
    preferences: Preferences,
) -> Result<Preferences, String> {
    let preferences = preferences.normalize();
    let store = app.store(SETTINGS_FILE).map_err(|err| err.to_string())?;
    let mut desktop = state.lock().unwrap();
    let value = serde_value(preferences);
    store.set(SETTINGS_KEY, value);
    if let Err(err) = store.save() {
        store.set(SETTINGS_KEY, serde_value(desktop.settings.preferences));
        return Err(format!("无法保存设置：{err}"));
    }
    desktop.settings.preferences = preferences;
    Ok(preferences)
}

fn serde_value(preferences: Preferences) -> serde_json::Value {
    serde_json::to_value(preferences).expect("CopyGlow preferences are JSON-compatible")
}

#[tauri::command]
fn hud_ready(state: State<'_, DesktopState>) {
    state.lock().unwrap().hud_ready = true;
}

#[tauri::command]
fn dismiss_hud(app: AppHandle, state: State<'_, DesktopState>, id: u32) -> Result<(), String> {
    if state.lock().unwrap().last_toast == id {
        if let Some(window) = app.get_webview_window("hud") {
            window.hide().map_err(|err| err.to_string())?;
        }
    }
    Ok(())
}

#[tauri::command]
fn preview(app: AppHandle) -> Result<(), String> {
    show_hud(&app, true)
}

struct ClipboardEvents(AppHandle);

impl ClipboardHandler for ClipboardEvents {
    fn on_clipboard_change(&mut self) {
        let app = self.0.clone();
        let _ = self.0.run_on_main_thread(move || {
            if let Err(error) = show_hud(&app, false) {
                eprintln!("CopyGlow HUD: {error}");
            }
        });
    }
}

fn wayland_session() -> bool {
    cfg!(target_os = "linux")
        && (std::env::var_os("WAYLAND_DISPLAY").is_some()
            || std::env::var("XDG_SESSION_TYPE").as_deref() == Ok("wayland"))
}

fn start_watcher(app: AppHandle) -> std::io::Result<()> {
    #[cfg(target_os = "linux")]
    if wayland_session() {
        report_watcher(&app, WatcherStatus::Wayland);
        return Ok(());
    }

    thread::Builder::new()
        .name("clipboard-watch".into())
        .spawn(move || {
            let mut watcher = match ClipboardWatcherContext::new() {
                Ok(watcher) => watcher,
                Err(error) => {
                    eprintln!("CopyGlow clipboard: {error}");
                    report_watcher(&app, WatcherStatus::Unavailable);
                    return;
                }
            };
            watcher.add_handler(ClipboardEvents(app.clone()));
            report_watcher(&app, WatcherStatus::Watching);
            // The platform watcher can panic if its OS connection drops.
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                watcher.start_watch();
            }));
            report_watcher(&app, WatcherStatus::Unavailable);
        })?;
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            show_settings(app)
        }))
        .plugin(tauri_plugin_store::Builder::default().build())
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_preferences,
            hud_ready,
            dismiss_hud,
            preview
        ])
        .setup(|app| {
            let store = app
                .store_builder(SETTINGS_FILE)
                .disable_auto_save()
                .build()?;
            let preferences = store
                .get(SETTINGS_KEY)
                .and_then(|value| serde_json::from_value::<Preferences>(value).ok())
                .unwrap_or_default()
                .normalize();
            app.manage(Mutex::new(Desktop {
                settings: Settings {
                    preferences,
                    watcher: WatcherStatus::Starting,
                },
                hud_ready: false,
                last_toast: 0,
            }));
            if !wayland_session() {
                if let Some(hud) = app.get_webview_window("hud") {
                    // Tao needs a GDK window to apply the input shape to a hidden HUD.
                    #[cfg(target_os = "linux")]
                    {
                        use gtk::prelude::WidgetExt;
                        hud.gtk_window()?.realize();
                    }
                    hud.set_ignore_cursor_events(true)?;
                }
            }

            let settings = MenuItem::with_id(app, "settings", "打开设置", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "退出 CopyGlow", true, None::<&str>)?;
            let enabled = CheckMenuItem::with_id(
                app,
                "enabled",
                "复制提示",
                true,
                preferences.enabled,
                None::<&str>,
            )?;
            let menu = Menu::with_items(app, &[&enabled, &settings, &quit])?;
            app.manage(enabled);
            let mut tray = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("CopyGlow")
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "enabled" => {
                        let item = app.state::<CheckMenuItem<tauri::Wry>>();
                        let state = app.state::<DesktopState>();
                        let mut prefs = state.lock().unwrap().settings.preferences;
                        prefs.enabled = !prefs.enabled;
                        match persist_preferences(app, &state, prefs) {
                            Ok(saved) => {
                                let _ = item.set_checked(saved.enabled);
                                let _ = app.emit_to("settings", "preferences-changed", saved);
                            }
                            Err(error) => {
                                let _ = item.set_checked(!prefs.enabled);
                                eprintln!("CopyGlow: {error}");
                                show_settings(app);
                                let _ = app.emit_to("settings", "preferences-error", error);
                            }
                        }
                    }
                    "settings" => show_settings(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if matches!(
                        event,
                        TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        }
                    ) {
                        show_settings(tray.app_handle());
                    }
                });
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.build(app)?;
            start_watcher(app.handle().clone())?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "settings" {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("CopyGlow failed to start");
}
