//! State shared between the UI commands and the background engine.

use pregsys_core::instance::Person;
use pregsys_core::sps::SocketLive;
use pregsys_core::mapping::Mapping;
use pregsys_core::model::AppData;
use pregsys_core::storage::Store;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Mutex;

pub enum EngineCmd {
    /// Settings or data changed: re-send everything.
    Resync,
    /// A Sync value was set in the app: drop any in-game change still held
    /// for it (it's older), then re-send.
    SyncSet(String),
    /// Mapping file or OSC settings changed: restart the connection.
    Restart,
    /// Short true/false pulse on an event parameter.
    Pulse(String, i64),
    /// Debug: pretend a WooHoo happened. `Some(roll)` forces the outcome.
    DebugWoohoo(Option<f64>),
    /// Debug: end the SPS WooHoo session (the next one counts right away).
    DebugNewSession,
    /// Debug: Test in Unity on or off (Av3Emulator stands in for VRChat).
    Unity(bool),
    /// Debug: kick right now.
    DebugKick(pregsys_core::movement::KickStrength),
    /// Debug: pretend your plug was inside someone long enough (giving).
    DebugGive,
    /// Feel it: a test buzz on OGB (true) or the controllers (false).
    TestFeel(bool),
    /// Show the belly in this instance (Settings > Safety hides it here).
    ShowHere,
    /// Exit: hand off to the avatar, save, then reply.
    Shutdown(Sender<()>),
}

/// One of your SPS plugs and how far inside someone it is (0 to 1).
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlugLive {
    pub name: String,
    pub value: f32,
    pub plug_type: pregsys_core::sps::PlugType,
    pub counts: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub vrchat_running: bool,
    /// Debug: Test in Unity is on (nothing is saved).
    pub unity: bool,
    /// This (or the last) VRChat run: when it started and when it closed.
    pub vrchat_since_ms: Option<i64>,
    pub vrchat_until_ms: Option<i64>,
    /// Earlier VRChat runs, oldest first.
    pub vrchat_runs: Vec<pregsys_core::instance::VrchatRun>,
    pub steamvr_running: bool,
    /// XSOverlay is running, and OVR Toolkit's notification API answers.
    pub xsoverlay_running: bool,
    pub ovr_toolkit_running: bool,
    /// A streaming or recording app that's running (its name): privacy mode
    /// turns on by itself while it runs (Settings > Look).
    pub recording_app: Option<String>,
    pub osc_active: bool,
    pub oscquery: bool,
    pub vrchat_found: bool,
    pub send_target: Option<String>,
    pub recv_port: Option<u16>,
    /// Also listening on VRChat's own output port (9001).
    pub backup_port: Option<u16>,
    /// The app's OSCQuery web port.
    pub query_port: Option<u16>,
    /// VRChat's OSCQuery address.
    pub vrchat_query: Option<String>,
    /// When anything last arrived from VRChat.
    pub last_heard_ms: Option<i64>,
    pub avatar_id: Option<String>,
    pub avatar_params: Option<Vec<String>>,
    /// Switching avatars: the new one is still loading.
    pub avatar_loading: bool,
    /// The Hide Belly Sync parameter's name (it can be renamed).
    pub hide_belly: Option<String>,
    pub last_stage: Option<f32>,
    pub last_extra: Option<f32>,
    pub log_dir: Option<String>,
    pub log_file: Option<String>,
    pub world_name: Option<String>,
    pub others: Vec<Person>,
    pub note: Option<String>,
    pub tray_available: bool,
    /// SPS sockets found on the current avatar, live values, and how close a session is to counting.
    pub sps_found: Vec<String>,
    pub sps_live: Vec<SocketLive>,
    pub sps_progress: f64,
    /// Your SPS plugs, how far inside someone (0 to 1).
    pub sps_plugs: Vec<PlugLive>,
    /// A WooHoo that didn't start labor, and why (until another one can count).
    pub woohoo_note: Option<String>,
    /// A WooHoo woke the baby up: busy until then.
    pub awake_until_ms: Option<i64>,
    /// VRChat says you're AFK (labor waits).
    pub afk: bool,
    /// Standing up (not seated or lying down), for "resting holds off labor".
    pub up: bool,
    /// VRChat's Upright value, for tuning (debug).
    pub upright: Option<f32>,
    /// Where "up or resting" comes from: "steamvr" or "vrchat".
    pub posture_source: String,
    /// SteamVR: headset below its highest (m), and lying down by the hip tracker.
    pub vr_drop_m: Option<f32>,
    pub vr_lying: Option<bool>,
    /// SteamVR: lying down by the headset's tilt.
    pub vr_tilted: Option<bool>,
    /// SteamVR: your saved standing height above the floor (m).
    pub vr_standing_m: Option<f32>,
    /// SteamVR: your normal height is proven this session (held 20 s in total).
    pub vr_proven: bool,
    /// SteamVR has said resting (by height) for 10 minutes while your avatar
    /// stands: the saved height may be off.
    pub vr_height_doubt: bool,
    /// Feel it: OGB's OSC port, when it's running (found over OSCQuery).
    pub ogb_port: Option<u16>,
    /// Feel it: SteamVR is connected and can buzz the controllers.
    pub vr_buzz_ready: bool,
    /// Feel it: PiShock's details are filled in, and shocks are armed for this run.
    pub pishock_ready: bool,
    pub pishock_armed: bool,
    /// What PiShock last said (or why it couldn't be reached).
    pub pishock_last: Option<String>,
    /// SteamVR: full-body trackers, and whether one is set as your waist.
    pub vr_trackers: u32,
    pub vr_waist: bool,
    /// SteamVR: the waist tracker is being tracked right now.
    pub vr_hip_tracked: bool,
    /// The worn avatar can show labor (it has the labor parameter).
    pub labor_supported: bool,
    /// Another avatar sharing this pregnancy that can show labor (when this one can't).
    pub labor_avatar: Option<String>,
    /// The current pregnancy's partner is in the instance (None = can't tell).
    pub partner_here: Option<bool>,
    /// Labor time so far on the current pregnancy (for the progress bar).
    pub labor_elapsed_ms: Option<i64>,
    /// Labor is waiting right now (the saved copy only updates now and then).
    pub labor_paused: Option<bool>,
    /// The instance you're in, from the log (None = not in a world, or no log).
    pub instance_kind: Option<pregsys_core::safety::InstanceKind>,
    /// Settings > Safety hides the belly in this instance.
    pub auto_hidden: bool,
    /// You showed the belly in this instance ("Show here").
    pub shown_here: bool,
    /// VRChat's Safe Mode is on and Settings > Safety hides the belly for it.
    pub safe_mode: bool,
    /// Settings > Safety: labor waits in this instance.
    pub labor_held: bool,
    pub mapping_path: String,
    pub data_dir: String,
}

/// Your posture from SteamVR's tracking (see `steamvr`).
#[derive(Debug, Clone, Copy)]
pub struct VrPosture {
    pub reading: pregsys_core::posture::Reading,
    /// Full-body trackers SteamVR has.
    pub trackers: u32,
    /// One of them is set as your waist (SteamVR > Manage Trackers).
    pub waist: bool,
    /// The waist tracker is being tracked right now.
    pub hip_tracked: bool,
    pub at_ms: i64,
}

pub struct Shared {
    /// Shocker limits, shared by the engine and the test-shock button.
    pub pi_limiter: Mutex<pregsys_core::haptics::PiLimiter>,
    /// PiShock: its account details and sender (Settings > Feel it).
    pub pishock: std::sync::Arc<crate::pishock::PiShock>,
    pub data: Mutex<AppData>,
    pub store: Store,
    pub data_dir: PathBuf,
    pub mapping_path: PathBuf,
    pub mapping: Mutex<Mapping>,
    pub status: Mutex<Status>,
    pub engine: Mutex<Option<Sender<EngineCmd>>>,
    pub dirty: AtomicBool,
    /// Test in Unity: your data as it was before. While it's here, nothing is
    /// saved, and turning the test off puts it back.
    pub unity_saved: Mutex<Option<AppData>>,
    pub load_warning: Mutex<Option<String>>,
    pub tray_available: AtomicBool,
    pub quitting: AtomicBool,
    /// Posture from SteamVR, while "Resting holds off labor" is on and SteamVR runs.
    pub vr_posture: Mutex<Option<VrPosture>>,
    /// "Set height now": the SteamVR thread measures your headset and answers
    /// with your height above the floor (or why it can't).
    pub vr_set_height: Mutex<Option<std::sync::mpsc::Sender<Result<f32, String>>>>,
    /// Notices waiting for the SteamVR thread to show (see `vr_notify`).
    pub vr_notice_queue: Mutex<Vec<(String, std::time::Instant)>>,
    /// Feel it: controller buzzes waiting for the SteamVR thread (it starts
    /// each one at its time, so they can be queued ahead).
    pub vr_buzz_queue: Mutex<Vec<VrBuzz>>,
    /// Feel it: SteamVR is connected and can buzz the controllers.
    pub vr_buzz_ready: AtomicBool,
}

/// One controller buzz for the SteamVR thread.
#[derive(Debug, Clone, Copy)]
pub struct VrBuzz {
    pub start: std::time::Instant,
    pub secs: f32,
    /// 0 to 1.
    pub amp: f32,
    /// The motor's frequency (see `haptics::Pulse`).
    pub hz: f32,
    pub hand: pregsys_core::haptics::Hand,
}

impl Shared {
    pub fn mark_dirty(&self) {
        self.dirty.store(true, Ordering::SeqCst);
    }

    pub fn send(&self, cmd: EngineCmd) {
        if let Some(tx) = self.engine.lock().unwrap().as_ref() {
            let _ = tx.send(cmd);
        }
    }

    pub fn testing_in_unity(&self) -> bool {
        self.unity_saved.lock().unwrap().is_some()
    }

    /// Saves, then sets the real data aside for a Unity test.
    pub fn unity_start(&self) -> Result<(), String> {
        self.save_if_dirty()?;
        let mut saved = self.unity_saved.lock().unwrap();
        if saved.is_none() {
            let mut d = self.data.lock().unwrap();
            *saved = Some(d.clone());
            // No instance left over from your last VRChat run.
            d.instance = Default::default();
        }
        Ok(())
    }

    /// Everything goes back as it was before the test, except your settings.
    pub fn unity_stop(&self) {
        let mut saved = self.unity_saved.lock().unwrap();
        let Some(mut before) = saved.take() else { return };
        let mut d = self.data.lock().unwrap();
        before.settings = d.settings.clone();
        if !before.settings.debug {
            pregsys_core::testbuddy::remove_all(&mut before, pregsys_core::now_ms());
            before.debug_people.clear();
        }
        *d = before;
        drop(d);
        self.mark_dirty();
    }

    /// Saves now if anything changed.
    pub fn save_if_dirty(&self) -> Result<(), String> {
        if self.testing_in_unity() {
            return Ok(());
        }
        if self.dirty.swap(false, Ordering::SeqCst) {
            let data = self.data.lock().unwrap().clone();
            if let Err(e) = self.store.save(&data) {
                self.dirty.store(true, Ordering::SeqCst);
                return Err(e.to_string());
            }
        }
        Ok(())
    }
}
