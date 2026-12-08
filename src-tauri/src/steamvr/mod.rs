//! The app's one SteamVR connection, shared by everything that needs SteamVR.
//! Each job lives in its own file and only says what it needs:
//! - `posture`: where your headset and waist tracker are, for "Resting holds
//!   off labor" (see `pregsys_core::posture`). Read only.
//! - `notices`: SteamVR notifications, the fallback for notifications in VR
//!   (see `vr_notify`): shown from a hidden, empty overlay that only owns them.
//! - `buzz`: Feel it on the controllers (SteamVR Input: an action manifest
//!   with one vibration action, bound to both hands for the common controllers).
//!
//! `api` loads OpenVR and connects. It connects only while SteamVR runs and a
//! job wants it: as a background app for posture alone (never starts SteamVR
//! or keeps it running), or as an overlay app when notifications or the buzz
//! are on (after checking SteamVR is up as a background app first, so it
//! never starts SteamVR either). Settings changes reconnect it the right way.
//!
//! A new job: add a field to `Want`, connect what it needs in `api::connect`,
//! and run it once a tick in `session`.
//!
//! Uses Valve's `openvr_api.dll` / `libopenvr_api.so` (shipped next to the app) through its C
//! function tables, so there's nothing to build. Windows and Linux.

#[cfg(not(any(windows, target_os = "linux")))]
pub fn spawn(_app: tauri::AppHandle, _shared: std::sync::Arc<crate::state::Shared>) {}

#[cfg(any(windows, target_os = "linux"))]
mod api;
#[cfg(any(windows, target_os = "linux"))]
mod buzz;
#[cfg(any(windows, target_os = "linux"))]
mod notices;
#[cfg(any(windows, target_os = "linux"))]
mod posture;

#[cfg(any(windows, target_os = "linux"))]
pub use win::spawn;

#[cfg(any(windows, target_os = "linux"))]
mod win {
    use super::api::{self, Api, EV_QUIT, EV_ROOM_SETUP_COMMITTED, EV_STANDING_ZERO_RESET};
    use super::posture::PostureReader;
    use crate::state::Shared;
    use std::sync::atomic::Ordering;
    use std::sync::Arc;
    use std::time::{Duration, Instant};
    use tauri::AppHandle;

    /// Looks for SteamVR this often.
    const RETRY: Duration = Duration::from_secs(5);
    /// Runs each job (reads the posture, shows notices, plays buzzes) this often.
    const TICK: Duration = Duration::from_millis(250);

    pub fn spawn(app: AppHandle, shared: Arc<Shared>) {
        let _ = std::thread::Builder::new().name("steamvr".into()).spawn(move || run(app, shared));
    }

    /// What the connection is for right now.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct Want {
        /// "Resting holds off labor" and "Use SteamVR tracking" are on (off:
        /// the engine goes by VRChat's values alone).
        pub posture: bool,
        /// SteamVR notifications are on (Settings > Notifications > In VR).
        pub notices: bool,
        /// Feel it: buzz the controllers.
        pub buzz: bool,
    }

    /// None while SteamVR isn't running or nothing needs it.
    fn want(shared: &Shared) -> Option<Want> {
        let w = {
            let s = &shared.data.lock().unwrap().settings;
            Want { posture: s.labor.resting_holds && s.vr_posture, notices: s.vr_notices.steamvr, buzz: s.haptics.controllers }
        };
        let running = shared.status.lock().unwrap().steamvr_running;
        (running && (w.posture || w.notices || w.buzz)).then_some(w)
    }

    fn run(app: AppHandle, shared: Arc<Shared>) {
        loop {
            std::thread::sleep(RETRY);
            let Some(w) = want(&shared) else {
                super::buzz::drop_waiting(&shared);
                continue;
            };
            let api = match api::connect(&app, w) {
                Ok(a) => a,
                Err(e) => {
                    log::warn!("SteamVR: {e}");
                    continue;
                }
            };
            shared.vr_buzz_ready.store(api.input.is_some(), Ordering::SeqCst);
            session(&shared, &api, w);
            shared.vr_buzz_ready.store(false, Ordering::SeqCst);
            *shared.vr_posture.lock().unwrap() = None;
            api.shutdown();
        }
    }

    /// Connected: runs each wanted job until SteamVR quits or what's wanted changes.
    fn session(shared: &Shared, api: &Api, w: Want) {
        let mut posture = w.posture.then(|| PostureReader::new(shared));
        let mut last_check = Instant::now();
        loop {
            while let Some(e) = api.poll_system() {
                match e.kind {
                    EV_QUIT => {
                        api.ack_quit();
                        return;
                    }
                    EV_ROOM_SETUP_COMMITTED | EV_STANDING_ZERO_RESET => {
                        if let Some(p) = posture.as_mut() {
                            p.floor_moved();
                        }
                    }
                    _ => {}
                }
            }
            if last_check.elapsed() >= Duration::from_secs(1) {
                last_check = Instant::now();
                if want(shared) != Some(w) {
                    return;
                }
                if let Some(p) = posture.as_mut() {
                    p.check_settings(shared);
                }
            }
            if let Some(p) = posture.as_mut() {
                p.read(shared, api);
            }
            if w.notices {
                super::notices::show_waiting(shared, api);
            }
            if api.input.is_some() {
                super::buzz::play_due(shared, api);
            }
            std::thread::sleep(TICK);
        }
    }
}
