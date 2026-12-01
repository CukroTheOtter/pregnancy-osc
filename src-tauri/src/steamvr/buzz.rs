//! Feel it on the controllers: SteamVR Input with one vibration action,
//! bound to both hands for the common controllers. The engine queues pulses
//! (`state::VrBuzz`, from `haptics::controller_pattern`); each tick hands
//! SteamVR the ones due soon, and it starts each on time.

use super::api::{self, Api, GetIfaceFn};
use crate::state::Shared;
use pregsys_core::haptics::Hand;
use std::time::{Duration, Instant};

const INPUT_VERSION: &[u8] = b"FnTable:IVRInput_010\0";
const IN_SET_MANIFEST: usize = 0;
const IN_ACTION_SET: usize = 1;
const IN_ACTION: usize = 2;
const IN_SOURCE: usize = 3;
const IN_UPDATE: usize = 4;
const IN_HAPTIC: usize = 21;
/// Pulses due this soon are handed to SteamVR now (it starts each on time).
const AHEAD: Duration = Duration::from_millis(400);
/// A pulse this late (SteamVR was busy) is skipped rather than played out of time.
const TOO_LATE: Duration = Duration::from_secs(1);
const ACTION_SET: &str = "/actions/pregnancy";
const ACTION: &str = "/actions/pregnancy/out/feel";
/// Controllers that get a binding for the buzz.
const CONTROLLER_TYPES: &[&str] =
    &["knuckles", "vive_controller", "oculus_touch", "holographic_controller", "hpmotioncontroller", "vive_cosmos_controller", "pico_controller", "pico4_controller"];

/// `VRActiveActionSet_t`.
#[repr(C)]
struct ActiveSet {
    set: u64,
    restrict: u64,
    secondary: u64,
    _pad: u32,
    priority: i32,
}

/// SteamVR Input handles for the buzz.
pub struct Input {
    table: *const usize,
    set: u64,
    action: u64,
    left: u64,
    right: u64,
}

/// Writes the action manifest (and its bindings); returns its path.
fn write_manifest() -> Result<std::path::PathBuf, String> {
    let dir = std::env::temp_dir().join("pregnancy-osc-steamvr");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let haptics = serde_json::json!([
        { "output": ACTION, "path": "/user/hand/left/output/haptic" },
        { "output": ACTION, "path": "/user/hand/right/output/haptic" },
    ]);
    let mut defaults = Vec::new();
    for t in CONTROLLER_TYPES {
        let file = format!("bindings_{t}.json");
        let binding = serde_json::json!({
            "controller_type": t,
            "description": "Pregnancy OSC: kicks and labor as a buzz",
            "name": "Pregnancy OSC",
            "bindings": { ACTION_SET: { "haptics": haptics } },
        });
        std::fs::write(dir.join(&file), binding.to_string()).map_err(|e| e.to_string())?;
        defaults.push(serde_json::json!({ "controller_type": t, "binding_url": file }));
    }
    let manifest = serde_json::json!({
        "default_bindings": defaults,
        "actions": [{ "name": ACTION, "type": "vibration" }],
        "action_sets": [{ "name": ACTION_SET, "usage": "leftright" }],
        "localization": [{ "language_tag": "en_US", ACTION_SET: "Pregnancy OSC", ACTION: "Kicks and labor" }],
    });
    let path = dir.join("actions.json");
    std::fs::write(&path, manifest.to_string()).map_err(|e| e.to_string())?;
    Ok(path)
}

/// SteamVR Input with our one vibration action.
pub fn connect(iface: GetIfaceFn) -> Result<Input, String> {
    let table = api::interface(iface, INPUT_VERSION).map_err(|e| format!("SteamVR has no input (error {e})"))?;
    let path = write_manifest()?;
    let c = |s: &str| format!("{s}\0");
    let set_manifest: unsafe extern "system" fn(*const u8) -> i32 = unsafe { api::f(table, IN_SET_MANIFEST) };
    let e = unsafe { set_manifest(c(&path.to_string_lossy()).as_ptr()) };
    if e != 0 {
        return Err(format!("SteamVR didn't take the action manifest (error {e})"));
    }
    let handle = |slot: usize, name: &str| -> Result<u64, String> {
        let f: unsafe extern "system" fn(*const u8, *mut u64) -> i32 = unsafe { api::f(table, slot) };
        let mut h = 0u64;
        let e = unsafe { f(c(name).as_ptr(), &mut h) };
        if e == 0 { Ok(h) } else { Err(format!("SteamVR input error {e} for {name}")) }
    };
    Ok(Input {
        table,
        set: handle(IN_ACTION_SET, ACTION_SET)?,
        action: handle(IN_ACTION, ACTION)?,
        left: handle(IN_SOURCE, "/user/hand/left")?,
        right: handle(IN_SOURCE, "/user/hand/right")?,
    })
}

/// Keeps our action set on (once a tick, or the buzz goes nowhere).
fn keep_active(i: &Input) {
    let f: unsafe extern "system" fn(*mut ActiveSet, u32, u32) -> i32 = unsafe { api::f(i.table, IN_UPDATE) };
    let mut set = ActiveSet { set: i.set, restrict: 0, secondary: 0, _pad: 0, priority: 0 };
    unsafe { f(&mut set, std::mem::size_of::<ActiveSet>() as u32, 1) };
}

/// One pulse on one or both controllers, starting `delay` seconds from now.
fn pulse(i: &Input, delay: f32, secs: f32, hz: f32, amp: f32, hand: Hand) {
    let f: unsafe extern "system" fn(u64, f32, f32, f32, f32, u64) -> i32 = unsafe { api::f(i.table, IN_HAPTIC) };
    let hands: &[u64] = match hand {
        Hand::Both => &[i.left, i.right],
        Hand::Left => &[i.left],
        Hand::Right => &[i.right],
    };
    for &h in hands {
        let e = unsafe { f(i.action, delay, secs, hz, amp.clamp(0.0, 1.0), h) };
        if e != 0 {
            log::warn!("SteamVR: buzz error {e}");
        }
    }
}

/// Hands SteamVR the pulses due soon, each starting on time.
pub fn play_due(shared: &Shared, api: &Api) {
    let Some(i) = &api.input else { return };
    keep_active(i);
    let now = Instant::now();
    let due: Vec<_> = {
        let mut q = shared.vr_buzz_queue.lock().unwrap();
        let (due, later): (Vec<_>, Vec<_>) = q.drain(..).partition(|b| b.start <= now + AHEAD);
        *q = later;
        due
    };
    for b in due {
        if now.saturating_duration_since(b.start) > TOO_LATE {
            continue;
        }
        pulse(i, b.start.saturating_duration_since(now).as_secs_f32(), b.secs, b.hz, b.amp, b.hand);
    }
}

/// Nothing will play them: old pulses would all go off at once later.
pub fn drop_waiting(shared: &Shared) {
    shared.vr_buzz_queue.lock().unwrap().clear();
}
