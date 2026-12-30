//! Pregnancy OSC desktop app.

mod commands;
mod engine;
mod pictures;
mod pishock;
mod state;
mod steamvr;
mod system;
mod trace;
mod updates;
mod vr_notify;

use pregsys_core::mapping::Mapping;
use pregsys_core::storage::Store;
use state::{EngineCmd, Shared, Status};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, RunEvent, WindowEvent};

pub fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// `--tray` always stays hidden; `--autostart` (started by itself) does with
/// "When it starts by itself: Stay in the tray".
fn starts_hidden(args: &[String], start_in_tray: bool) -> bool {
    args.iter().any(|a| a == "--tray") || (start_in_tray && args.iter().any(|a| a == "--autostart"))
}

/// Hands the avatar back, saves, then exits.
pub fn request_quit(app: &AppHandle) {
    let shared = app.state::<Arc<Shared>>().inner().clone();
    if shared.quitting.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let (tx, rx) = mpsc::channel();
        shared.send(EngineCmd::Shutdown(tx));
        let _ = rx.recv_timeout(Duration::from_secs(3));
        let _ = shared.save_if_dirty();
        app.exit(0);
    });
}

/// Shows a notification in your headset if it can (see `vr_notify`), else as
/// a desktop notification (if that's on): never both.
pub fn notify(app: &AppHandle, title: &str, body: &str) {
    let shared = app.state::<Arc<Shared>>();
    if !vr_notify::send(&shared, title, body).is_empty() {
        return;
    }
    let on = shared.data.lock().unwrap().settings.notifications;
    if on {
        desktop_notify(app, title, body);
    }
}

/// Your computer's own notification (Windows, Linux, macOS).
pub fn desktop_notify(app: &AppHandle, title: &str, body: &str) {
    use tauri_plugin_notification::NotificationExt;
    let _ = app.notification().builder().title(title).body(body).show();
}

pub fn set_os_autostart(app: &AppHandle, enable: bool) -> Result<(), String> {
    use tauri_plugin_autostart::ManagerExt;
    let al = app.autolaunch();
    if enable { al.enable() } else { al.disable() }.map_err(|e| format!("Could not change start with OS: {e}"))
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open Pregnancy OSC", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &quit])?;
    let mut b = TrayIconBuilder::with_id("main")
        .tooltip("Pregnancy OSC")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, e| match e.id.as_ref() {
            "open" => show_main(app),
            "quit" => request_quit(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        b = b.icon(icon.clone());
    }
    b.build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let args: Vec<String> = std::env::args().collect();
    // Testing: real data is read, nothing is changed on disk for this whole run.
    let no_save = args.iter().any(|a| a == "--no-save");

    let app = tauri::Builder::default()
        // Must be first: a second launch just focuses the running window.
        // Started by itself while already running (VRCX with VRChat, log-in, SteamVR;
        // easy with "keep running in the tray"): stay hidden, as a first start would.
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            let in_tray = app.try_state::<Arc<Shared>>().is_some_and(|s| s.data.lock().unwrap().settings.start_in_tray);
            if !starts_hidden(&args, in_tray) {
                show_main(app);
            }
        }))
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec!["--autostart"])))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(updates::Pending::default())
        .setup(move |app| {
            let handle = app.handle().clone();
            // App dirs follow the OS (XDG on Linux, Flatpak-aware).
            let real_dir = app.path().app_data_dir()?;
            let real_mapping = app.path().app_config_dir()?.join("osc-parameters.json");
            // --no-save: what would be written (pictures, the debug trace, a copy
            // of the mapping) goes to a temp folder instead.
            let data_dir = if no_save { std::env::temp_dir().join("pregnancy-osc-no-save") } else { real_dir.clone() };
            std::fs::create_dir_all(&data_dir)?;
            let mapping_path = if no_save {
                let copy = data_dir.join("osc-parameters.json");
                let _ = std::fs::remove_file(&copy);
                let _ = std::fs::copy(&real_mapping, &copy);
                copy
            } else {
                real_mapping
            };
            let mapping = Mapping::load_or_create(&mapping_path).unwrap_or_default();

            let store = if no_save { Store::read_only(&real_dir) } else { Store::new(&real_dir) };
            let (data, warning) = match store.load() {
                Ok(x) => x,
                Err(e) => return Err(e.to_string().into()),
            };
            let warning = if no_save { warning.or(Some("Started with --no-save: nothing is saved until you restart the app normally.".into())) } else { warning };
            let mut data = data;
            pregsys_core::actions::ensure_cycle(&mut data, pregsys_core::now_ms());
            pregsys_core::actions::ensure_all_genders(&mut data);
            let today = chrono_today();
            let _ = store.daily_backup(&today);

            let pishock = pishock::PiShock::new(data_dir.clone(), store.is_read_only());
            let shared = Arc::new(Shared {
                pi_limiter: Mutex::new(Default::default()),
                pishock,
                data: Mutex::new(data),
                store,
                data_dir: data_dir.clone(),
                mapping_path: mapping_path.clone(),
                mapping: Mutex::new(mapping),
                status: Mutex::new(Status {
                    mapping_path: mapping_path.to_string_lossy().to_string(),
                    data_dir: data_dir.to_string_lossy().to_string(),
                    ..Default::default()
                }),
                engine: Mutex::new(None),
                dirty: AtomicBool::new(false),
                unity_saved: Default::default(),
                load_warning: Mutex::new(warning),
                tray_available: AtomicBool::new(false),
                quitting: AtomicBool::new(false),
                vr_posture: Mutex::new(None),
                vr_set_height: Mutex::new(None),
                vr_notice_queue: Mutex::new(Vec::new()),
                vr_buzz_queue: Mutex::new(Vec::new()),
                vr_buzz_ready: Default::default(),
            });
            app.manage(shared.clone());

            // Some Linux desktops have no tray; the app must still work.
            let tray_ok = build_tray(&handle).is_ok();
            shared.tray_available.store(tray_ok, Ordering::SeqCst);

            engine::spawn(handle.clone(), shared.clone());
            steamvr::spawn(handle.clone(), shared.clone());

            let start_in_tray = shared.data.lock().unwrap().settings.start_in_tray;
            // After an update, the window opens again if it was open (the relaunch
            // reuses the first start's --autostart / --tray).
            let was_open = updates::take_window_open(&data_dir);
            let hide = starts_hidden(&args, start_in_tray) && !was_open;
            if let Some(w) = app.get_webview_window("main") {
                if !hide {
                    let _ = w.show();
                } else if !tray_ok {
                    // No tray to hide in: start minimized instead.
                    let _ = w.show();
                    let _ = w.minimize();
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let app = window.app_handle();
                let shared = app.state::<Arc<Shared>>();
                let to_tray = shared.data.lock().unwrap().settings.close_to_tray;
                if to_tray && shared.tray_available.load(Ordering::SeqCst) && !shared.quitting.load(Ordering::SeqCst) {
                    // Keep running in the tray.
                    api.prevent_close();
                    let _ = window.hide();
                } else {
                    api.prevent_close();
                    request_quit(app);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_data,
            commands::get_status,
            commands::take_load_warning,
            commands::save_settings,
            commands::create_pregnancy,
            commands::save_pregnancy,
            commands::end_pregnancy,
            commands::delete_pregnancy,
            commands::set_current_pregnancy,
            commands::set_partner,
            commands::set_kick_mood,
            commands::set_waiting_partner,
            commands::save_avatar,
            commands::delete_avatar,
            commands::delete_avatars,
            commands::create_group,
            commands::set_avatar_group,
            commands::rename_group,
            commands::delete_group,
            commands::set_species_answer,
            commands::forget_person,
            commands::set_my_partner,
            commands::check_problems,
            commands::find_out_now,
            commands::used_protection,
            commands::fix_problem,
            commands::forget_standing_height,
            commands::set_standing_height_now,
            commands::test_notice,
            commands::import_community_table,
            commands::save_journal_entry,
            commands::delete_journal_entry,
            commands::add_keepsake,
            commands::pulse,
            commands::export_backup,
            commands::import_backup,
            commands::reset_data,
            commands::get_mapping,
            commands::save_mapping,
            commands::reset_mapping,
            commands::reload_mapping,
            commands::open_path,
            commands::set_sync_value,
            commands::show_belly_here,
            commands::test_feel,
            commands::get_pishock,
            commands::save_pishock,
            commands::test_pishock,
            commands::find_shockers,
            commands::add_shocker,
            commands::remove_shocker,
            commands::update_shocker,
            commands::arm_pishock,
            commands::open_system_page,
            commands::open_feedback_page,
            commands::open_troubleshooting,
            commands::copy_details,
            commands::default_log_dirs,
            commands::write_file,
            commands::partner_picture,
            commands::avatar_preview,
            commands::add_avatar,
            commands::dismiss_reveal,
            commands::debug_woohoo,
            commands::debug_reveal_now,
            commands::debug_set_cycle_day,
            commands::debug_add_person,
            commands::debug_test_buddy,
            commands::debug_labor,
            commands::debug_cancel_labor,
            commands::debug_new_woohoo_session,
            commands::debug_set_babies,
            commands::debug_remove_person,
            commands::debug_picture,
            commands::debug_kick,
            commands::debug_give,
            commands::debug_unity,
            commands::debug_clear_test_achievements,
            commands::give_birth,
            commands::hatch_eggs,
            commands::set_avatar_eggs,
            commands::start_labor,
            commands::restart_cycle,
            commands::quit_app,
            updates::app_version,
            updates::check_update,
            updates::install_update,
            updates::release_notes,
            updates::open_release_page,
            updates::open_repo_page,
            updates::open_note_link,
            updates::open_vote_page,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Pregnancy OSC");

    app.run(|app, event| {
        if let RunEvent::ExitRequested { api, .. } = event {
            let shared = app.state::<Arc<Shared>>();
            if !shared.quitting.load(Ordering::SeqCst) {
                api.prevent_exit();
                request_quit(app);
            }
        }
    });
}

/// Local date as YYYY-MM-DD for backup names.
fn chrono_today() -> String {
    let secs = pregsys_core::now_ms() / 1000;
    let days = secs.div_euclid(86_400);
    // Civil-from-days (UTC is fine for a backup file name).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:04}-{:02}-{:02}", if m <= 2 { y + 1 } else { y }, m, d)
}
