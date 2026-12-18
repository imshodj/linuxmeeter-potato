#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod instance;
mod stuck_capture;

use std::sync::atomic::{AtomicBool, Ordering};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};
use std::time::Duration;

use lm_engine::backup::{self, BackupInfo};
use lm_engine::persist::{same_layout, Profile};
use lm_protocol::{
    AppState, BusId, CompParams, DeessParams, DenoiseParams, EngineCommand, EngineEvent, EqParams, GateParams, LimiterParams,
    StripId, Target,
};
use tauri::{Emitter, Manager};

struct AppData {
    cmd_tx: pipewire::channel::Sender<EngineCommand>,
    state: Arc<RwLock<Option<AppState>>>,
}

fn send(data: &tauri::State<AppData>, cmd: EngineCommand) -> Result<(), String> {
    data.cmd_tx.send(cmd).map_err(|_| "engine unavailable".to_string())
}

#[tauri::command]
fn get_state(data: tauri::State<AppData>) -> Result<AppState, String> {
    // The engine builds its graph asynchronously at startup; wait briefly.
    for _ in 0..50 {
        if let Some(s) = data.state.read().expect("state lock").clone() {
            return Ok(s);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err("engine not ready".into())
}

#[tauri::command]
fn set_gain(data: tauri::State<AppData>, target: Target, db: f64) -> Result<(), String> {
    send(&data, EngineCommand::SetGain { target, db: db as f32 })
}

#[tauri::command]
fn set_mute(data: tauri::State<AppData>, target: Target, mute: bool) -> Result<(), String> {
    send(&data, EngineCommand::SetMute { target, mute })
}

#[tauri::command]
fn set_solo(data: tauri::State<AppData>, strip_id: StripId, solo: bool) -> Result<(), String> {
    send(&data, EngineCommand::SetSolo { strip: strip_id, solo })
}

#[tauri::command]
fn set_mono(data: tauri::State<AppData>, strip_id: StripId, mono: bool) -> Result<(), String> {
    send(&data, EngineCommand::SetMono { strip: strip_id, mono })
}

#[tauri::command]
fn set_route(data: tauri::State<AppData>, strip_id: StripId, bus: BusId, on: bool) -> Result<(), String> {
    send(&data, EngineCommand::SetRoute { strip: strip_id, bus, on })
}

#[tauri::command]
fn set_gate_params(data: tauri::State<AppData>, strip_id: StripId, params: GateParams) -> Result<(), String> {
    send(&data, EngineCommand::SetGateParams { strip: strip_id, params })
}

#[tauri::command]
fn set_comp_params(data: tauri::State<AppData>, strip_id: StripId, params: CompParams) -> Result<(), String> {
    send(&data, EngineCommand::SetCompParams { strip: strip_id, params })
}

#[tauri::command]
fn set_denoise_params(data: tauri::State<AppData>, strip_id: StripId, params: DenoiseParams) -> Result<(), String> {
    send(&data, EngineCommand::SetDenoiseParams { strip: strip_id, params })
}

#[tauri::command]
fn set_deess_params(data: tauri::State<AppData>, strip_id: StripId, params: DeessParams) -> Result<(), String> {
    send(&data, EngineCommand::SetDeessParams { strip: strip_id, params })
}

#[tauri::command]
fn set_eq_params(data: tauri::State<AppData>, target: Target, params: EqParams) -> Result<(), String> {
    send(&data, EngineCommand::SetEqParams { target, params })
}

#[tauri::command]
fn set_limiter_params(data: tauri::State<AppData>, bus: BusId, params: LimiterParams) -> Result<(), String> {
    send(&data, EngineCommand::SetLimiterParams { bus, params })
}

#[tauri::command]
fn set_strip_device(data: tauri::State<AppData>, strip_id: StripId, hw_key: String) -> Result<(), String> {
    send(&data, EngineCommand::SetStripDevice { strip: strip_id, hw_key })
}

#[tauri::command]
fn set_bus_target(data: tauri::State<AppData>, bus: BusId, hw_key: String) -> Result<(), String> {
    send(&data, EngineCommand::SetBusTarget { bus, hw_key })
}

#[tauri::command]
fn set_default_output(data: tauri::State<AppData>, on: bool) -> Result<(), String> {
    send(&data, EngineCommand::SetDefaultOutput { on })
}

#[tauri::command]
fn set_fx(data: tauri::State<AppData>, target: Target, on: bool) -> Result<(), String> {
    send(&data, EngineCommand::SetFx { target, on })
}

#[tauri::command]
fn show_fx(data: tauri::State<AppData>, target: Target) -> Result<(), String> {
    send(&data, EngineCommand::ShowFx { target })
}

/// Set by [`repair`]; the exit handler then starts over instead of ending.
static RESTART: AtomicBool = AtomicBool::new(false);

/// Rebuild everything from the saved profile: virtual devices, links, volumes
/// and the default output. A whole fresh process, because that also recovers
/// from a lost PipeWire connection or a dead engine thread.
///
/// First reopen any jammed capture card (see [`stuck_capture`]). That runs
/// while the mixer is still up, because the mixer may be what holds the card
/// open; `async` keeps the ~2 s check off the main thread.
#[tauri::command(async)]
fn repair(app: tauri::AppHandle) {
    tracing::info!("repair requested; checking capture cards");
    let (fixed, failed) = stuck_capture::fix();
    if !fixed.is_empty() {
        tracing::info!("reopened jammed capture cards: {}", fixed.join(", "));
    }
    if !failed.is_empty() {
        tracing::warn!("capture cards still jammed (replug them): {}", failed.join(", "));
    }
    tracing::info!("restarting the mixer");
    RESTART.store(true, Ordering::SeqCst);
    app.exit(0);
}

type UiPrefs = BTreeMap<String, String>;

fn snapshot(data: &tauri::State<AppData>) -> Result<AppState, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    send(data, EngineCommand::Snapshot(tx))?;
    rx.recv_timeout(Duration::from_secs(2)).map_err(|_| "The mixer is not ready yet. Try again in a moment.".into())
}

fn profile(app: AppState) -> Profile {
    Profile { take_default_output: app.take_default_output, strips: app.strips, buses: app.buses }
}

#[tauri::command]
fn list_backups() -> Vec<BackupInfo> {
    backup::list(&backup::dir())
}

#[tauri::command]
fn save_backup(data: tauri::State<AppData>, name: String, ui: UiPrefs) -> Result<(), String> {
    backup::save(&backup::dir(), &name, profile(snapshot(&data)?), ui)
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Restored {
    ui: UiPrefs,
    /// The backup has different strips or buses: finish with `repair`.
    needs_restart: bool,
}

/// `ui` is the current display preferences, kept with the undo copy.
#[tauri::command]
fn restore_backup(data: tauri::State<AppData>, name: String, ui: UiPrefs) -> Result<Restored, String> {
    let dir = backup::dir();
    // Read it first: it may be the undo copy that is about to be replaced.
    let b = backup::load(&dir, &name)?;
    let now = snapshot(&data)?;
    let needs_restart = !same_layout((&now.strips, &now.buses), (&b.mixer.strips, &b.mixer.buses));
    backup::save(&dir, backup::UNDO, profile(now), ui)?;
    let Profile { strips, buses, take_default_output } = b.mixer;
    send(&data, EngineCommand::Restore { strips, buses, take_default_output })?;
    Ok(Restored { ui: b.ui, needs_restart })
}

/// A backup file the user picked from anywhere: copied into the backups
/// folder, then restored. Returns the name it was given there.
#[tauri::command]
fn import_backup(file_name: String, text: String) -> Result<String, String> {
    let dir = backup::dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    backup::import(&dir, &file_name, &text)
}

#[tauri::command]
fn delete_backup(name: String) -> Result<(), String> {
    backup::delete(&backup::dir(), &name)
}

#[tauri::command]
fn open_backup_folder() -> Result<(), String> {
    let dir = backup::dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut child = std::process::Command::new("xdg-open").arg(dir).spawn().map_err(|e| e.to_string())?;
    std::thread::spawn(move || child.wait()); // reap it
    Ok(())
}

/// Replace this process in place. Same PID, so systemd still sees the app it
/// started. No arguments: the user is looking at the window, so reopen it.
fn restart_in_place() {
    use std::os::unix::process::CommandExt;
    let Ok(exe) = std::env::current_exe() else { return };
    // After a package upgrade the kernel reports the old, unlinked file.
    let exe = exe.to_string_lossy().trim_end_matches(" (deleted)").to_string();
    let err = std::process::Command::new(exe).exec();
    tracing::error!("restart failed: {err}");
}

/// Start/stop meter frames to follow window visibility. Each frame costs a
/// script evaluation in the webview plus a canvas repaint per meter, so a
/// mixer parked in the tray should not be paying for either.
fn set_meters<R: tauri::Runtime, M: Manager<R>>(manager: &M, on: bool) {
    if let Some(data) = manager.try_state::<AppData>() {
        let _ = data.cmd_tx.send(EngineCommand::SetMetersEnabled { on });
    }
}

fn show_main(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
        set_meters(app, true);
    }
}

/// Hand GTK the launcher's activation token; its next `present` spends it.
/// Without one, Wayland compositors may refuse to raise a visible window.
/// Main thread only.
fn use_activation_token(token: &str) {
    use gtk::{gdk::prelude::DisplayExtManual, glib::ObjectType};
    let Ok(token) = std::ffi::CString::new(token) else { return };
    let Some(display) = gtk::gdk::Display::default() else { return };
    if !display.backend().is_wayland() {
        return;
    }
    // SAFETY: GTK is initialized, this is the main thread, and the backend
    // check above guarantees a GdkWaylandDisplay. GDK copies the string.
    unsafe {
        gdk_wayland_sys::gdk_wayland_display_set_startup_notification_id(
            display.as_ptr() as *mut _,
            token.as_ptr(),
        );
    }
}

fn autostart_path() -> std::path::PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::PathBuf::from(std::env::var_os("HOME").expect("HOME not set")).join(".config")
        })
        .join("autostart/linuxmeeter.desktop")
}

#[tauri::command]
fn get_autostart() -> bool {
    autostart_path().exists()
}

#[tauri::command]
fn set_autostart(on: bool) -> Result<(), String> {
    let path = autostart_path();
    if on {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let entry = format!(
            "[Desktop Entry]\nType=Application\nName=linuxmeeter\nComment=Virtual audio mixer\nExec={} --minimized\nTerminal=false\nX-GNOME-Autostart-enabled=true\n",
            exe.display()
        );
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        std::fs::write(&path, entry).map_err(|e| e.to_string())
    } else {
        match std::fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.to_string()),
        }
    }
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();

    // Before the engine: a second one must never touch the audio graph.
    let minimized = std::env::args().any(|a| a == "--minimized");
    let request = instance::Request {
        show: !minimized,
        token: std::env::var("XDG_ACTIVATION_TOKEN").ok(),
    };
    let listener = match instance::acquire(&instance::session_name(), &request, Duration::from_secs(10)) {
        Ok(instance::Instance::First(l)) => l,
        Ok(instance::Instance::AlreadyRunning) => {
            tracing::info!("already running; using the existing mixer");
            return;
        }
        Err(e) => {
            tracing::error!("cannot start: {e}");
            std::process::exit(1);
        }
    };

    let engine = lm_engine::engine::spawn();
    let cmd_tx = engine.cmd_tx.clone();
    let state: Arc<RwLock<Option<AppState>>> = Arc::new(RwLock::new(None));

    tauri::Builder::default()
        .manage(AppData { cmd_tx: engine.cmd_tx.clone(), state: state.clone() })
        .invoke_handler(tauri::generate_handler![
            get_state,
            set_gain,
            set_mute,
            set_solo,
            set_mono,
            set_route,
            set_gate_params,
            set_comp_params,
            set_denoise_params,
            set_deess_params,
            set_eq_params,
            set_limiter_params,
            set_strip_device,
            set_bus_target,
            set_default_output,
            set_fx,
            show_fx,
            get_autostart,
            set_autostart,
            repair,
            list_backups,
            save_backup,
            restore_backup,
            import_backup,
            delete_backup,
            open_backup_folder,
        ])
        .setup(move |app| {
            // Pump engine events into the webview.
            let handle = app.handle().clone();
            let evt_rx = engine.evt_rx;
            std::thread::Builder::new()
                .name("lm-event-pump".into())
                .spawn(move || {
                    while let Ok(evt) = evt_rx.recv() {
                        match evt {
                            EngineEvent::State(s) => {
                                *state.write().expect("state lock") = Some(s.clone());
                                let _ = handle.emit("state_changed", &s);
                            }
                            EngineEvent::Meters(f) => {
                                let _ = handle.emit("meters", &f);
                            }
                        }
                    }
                })
                .expect("spawn event pump");

            // Tray: closing the window hides it; the engine (and all virtual
            // devices) keeps running until Quit.
            let show = tauri::menu::MenuItem::with_id(app, "show", "Show mixer", true, None::<&str>)?;
            let quit = tauri::menu::MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = tauri::menu::Menu::with_items(app, &[&show, &quit])?;
            tauri::tray::TrayIconBuilder::with_id("main")
                .icon(app.default_window_icon().expect("window icon").clone())
                .tooltip("linuxmeeter")
                .menu(&menu)
                .show_menu_on_left_click(true)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => {
                        show_main(app);
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;

            if minimized {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.hide();
                    set_meters(app, false);
                }
            }

            let handle = app.handle().clone();
            instance::serve(listener, move |req, reply| {
                let app = handle.clone();
                // Reply from the main loop, so a quitting mixer never claims
                // to have shown a window.
                let _ = handle.run_on_main_thread(move || {
                    if req.show {
                        if let Some(t) = &req.token {
                            use_activation_token(t);
                        }
                        show_main(&app);
                    }
                    reply.done();
                });
            })?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                // Close-to-tray: keep the mixer (and its devices) alive, but
                // stop metering — nothing can see it.
                api.prevent_close();
                let _ = window.hide();
                set_meters(window, false);
            }
        })
        .build(tauri::generate_context!())
        .expect("error building linuxmeeter")
        .run(move |_app, event| {
            if let tauri::RunEvent::Exit = event {
                // Graceful engine shutdown -> modules unload -> zero lm.* nodes left.
                let _ = cmd_tx.send(EngineCommand::Shutdown);
                std::thread::sleep(Duration::from_millis(200));
                if RESTART.load(Ordering::SeqCst) {
                    restart_in_place();
                }
            }
        });
}
