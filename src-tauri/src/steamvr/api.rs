//! Loading OpenVR and connecting to SteamVR, and the system calls every job
//! shares (events, poses, device info, settings). Function table slots and
//! constants are from openvr_capi.h (OpenVR 2.5.1).

use super::win::Want;
use tauri::{AppHandle, Manager};

/// VRApplication_Overlay: overlays, notifications and SteamVR Input.
const APP_OVERLAY: i32 = 2;
/// VRApplication_Background: doesn't start SteamVR, doesn't keep it running.
const APP_BACKGROUND: i32 = 3;
const SYSTEM_VERSION: &[u8] = b"FnTable:IVRSystem_022\0";
const SETTINGS_VERSION: &[u8] = b"FnTable:IVRSettings_003\0";
pub const MAX_DEVICES: usize = 64;
pub const CLASS_HMD: i32 = 1;
pub const CLASS_TRACKER: i32 = 3;
/// ETrackingResult: Running_OK.
const TRACKING_OK: i32 = 200;
/// EDeviceActivityLevel: Unknown, and in use (the headset's on your head).
const ACTIVITY_UNKNOWN: i32 = -1;
const ACTIVITY_IN_USE: i32 = 1;
pub const PROP_REGISTERED_TYPE: i32 = 1036;
pub const PROP_CONTROLLER_TYPE: i32 = 7000;
pub const EV_QUIT: u32 = 700;
/// Room setup done, or the standing pose reset: the floor may have moved.
pub const EV_ROOM_SETUP_COMMITTED: u32 = 807;
pub const EV_STANDING_ZERO_RESET: u32 = 808;
const SYS_POSES: usize = 11;
const SYS_ACTIVITY: usize = 15;
const SYS_DEVICE_CLASS: usize = 19;
const SYS_STRING_PROP: usize = 27;
const SYS_POLL_NEXT_EVENT: usize = 29;
const SYS_ACK_QUIT: usize = 43;
const SET_GET_STRING: usize = 8;

/// `VREvent_t` on Windows: 3 u32s, padding, then a 48-byte union.
#[cfg(windows)]
#[repr(C)]
#[derive(Clone, Copy)]
pub struct VrEvent {
    pub kind: u32,
    device: u32,
    age: f32,
    _pad: u32,
    data: [u64; 6],
}

/// `VREvent_t` on Linux: openvr.h packs its structs to 4 bytes there, so the
/// union follows the 3 u32s straight away (60 bytes, not 64).
#[cfg(not(windows))]
#[repr(C)]
#[derive(Clone, Copy)]
pub struct VrEvent {
    pub kind: u32,
    device: u32,
    age: f32,
    data: [u32; 12],
}

/// `TrackedDevicePose_t`: a 3x4 pose matrix, velocities, result and flags.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Pose {
    pub m: [[f32; 4]; 3],
    velocity: [f32; 3],
    angular: [f32; 3],
    result: i32,
    valid: bool,
    connected: bool,
}

impl Pose {
    /// Its position (x, y, z, y up), if it's tracked properly right now
    /// (not "valid but out of range" or calibrating, where glitches live).
    pub fn position(&self) -> Option<[f32; 3]> {
        (self.valid && self.connected && self.result == TRACKING_OK).then_some([self.m[0][3], self.m[1][3], self.m[2][3]])
    }

    /// How upright it is: its up direction's vertical share (1 = level).
    pub fn upright(&self) -> f32 {
        self.m[1][1]
    }
}

type InitFn = unsafe extern "system" fn(*mut i32, i32) -> isize;
type ShutdownFn = unsafe extern "system" fn();
pub type GetIfaceFn = unsafe extern "system" fn(*const u8, *mut i32) -> isize;

/// A live connection. Each job's handles are `None` when it isn't wanted.
pub struct Api {
    shutdown: ShutdownFn,
    sys: *const usize,
    settings: *const usize,
    /// Overlay mode only: the notifications table and our hidden overlay.
    pub notices: Option<(*const usize, u64)>,
    /// Overlay mode only, when buzzing is on.
    pub input: Option<super::buzz::Input>,
}

/// A function from a table slot.
pub unsafe fn f<T: Copy>(table: *const usize, i: usize) -> T {
    let p = *table.add(i);
    std::mem::transmute_copy(&p)
}

/// Asks SteamVR for one of its interfaces (null on failure).
pub fn interface(iface: GetIfaceFn, version: &[u8]) -> Result<*const usize, i32> {
    let mut err = 0;
    let table = unsafe { iface(version.as_ptr(), &mut err) } as *const usize;
    if table.is_null() || err != 0 { Err(err) } else { Ok(table) }
}

impl Api {
    pub fn shutdown(&self) {
        unsafe { (self.shutdown)() }
    }

    pub fn poll_system(&self) -> Option<VrEvent> {
        let f: unsafe extern "system" fn(*mut VrEvent, u32) -> bool = unsafe { f(self.sys, SYS_POLL_NEXT_EVENT) };
        let mut e: VrEvent = unsafe { std::mem::zeroed() };
        unsafe { f(&mut e, std::mem::size_of::<VrEvent>() as u32) }.then_some(e)
    }

    pub fn ack_quit(&self) {
        let f: unsafe extern "system" fn() = unsafe { f(self.sys, SYS_ACK_QUIT) };
        unsafe { f() }
    }

    /// Every device's pose in a tracking space.
    pub fn poses(&self, universe: i32) -> Vec<Pose> {
        let f: unsafe extern "system" fn(i32, f32, *mut Pose, u32) = unsafe { f(self.sys, SYS_POSES) };
        let mut out: Vec<Pose> = vec![unsafe { std::mem::zeroed() }; MAX_DEVICES];
        unsafe { f(universe, 0.0, out.as_mut_ptr(), MAX_DEVICES as u32) };
        out
    }

    /// The device is being worn or used (unknown counts as yes).
    pub fn in_use(&self, i: usize) -> bool {
        let f: unsafe extern "system" fn(u32) -> i32 = unsafe { f(self.sys, SYS_ACTIVITY) };
        matches!(unsafe { f(i as u32) }, ACTIVITY_IN_USE | ACTIVITY_UNKNOWN)
    }

    pub fn class(&self, i: usize) -> i32 {
        let f: unsafe extern "system" fn(u32) -> i32 = unsafe { f(self.sys, SYS_DEVICE_CLASS) };
        unsafe { f(i as u32) }
    }

    pub fn string_prop(&self, i: usize, prop: i32) -> String {
        let f: unsafe extern "system" fn(u32, i32, *mut u8, u32, *mut i32) -> u32 = unsafe { f(self.sys, SYS_STRING_PROP) };
        let mut buf = [0u8; 256];
        let mut err = 0;
        unsafe { f(i as u32, prop, buf.as_mut_ptr(), buf.len() as u32, &mut err) };
        c_string(&buf)
    }

    pub fn setting(&self, section: &str, key: &str) -> String {
        let f: unsafe extern "system" fn(*const u8, *const u8, *mut u8, u32, *mut i32) = unsafe { f(self.settings, SET_GET_STRING) };
        let (section, key) = (format!("{section}\0"), format!("{key}\0"));
        let mut buf = [0u8; 256];
        let mut err = 0;
        unsafe { f(section.as_ptr(), key.as_ptr(), buf.as_mut_ptr(), buf.len() as u32, &mut err) };
        if err != 0 {
            return String::new();
        }
        c_string(&buf)
    }
}

fn c_string(buf: &[u8]) -> String {
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    String::from_utf8_lossy(&buf[..end]).to_string()
}

/// Valve's OpenVR library, shipped next to the app.
#[cfg(windows)]
const LIB: &str = "openvr_api.dll";
#[cfg(not(windows))]
const LIB: &str = "libopenvr_api.so";

/// Loads the library (once; it stays loaded) and returns a lookup for its functions.
#[cfg(windows)]
fn load(path: &std::path::Path) -> Result<impl Fn(&[u8]) -> Result<usize, String>, String> {
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    let wide: Vec<u16> = path.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
    let lib = unsafe { LoadLibraryW(wide.as_ptr()) };
    if lib.is_null() {
        return Err(format!("{LIB} not found at {}", path.display()));
    }
    Ok(move |name: &[u8]| unsafe { GetProcAddress(lib, name.as_ptr()) }.map(|f| f as usize).ok_or_else(|| format!("{LIB} is missing a function")))
}

#[cfg(not(windows))]
fn load(path: &std::path::Path) -> Result<impl Fn(&[u8]) -> Result<usize, String>, String> {
    let c = std::ffi::CString::new(path.to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
    let lib = unsafe { libc::dlopen(c.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
    if lib.is_null() {
        return Err(format!("{LIB} not found at {}", path.display()));
    }
    let lib = lib as usize;
    Ok(move |name: &[u8]| {
        let f = unsafe { libc::dlsym(lib as *mut libc::c_void, name.as_ptr() as *const libc::c_char) };
        if f.is_null() { Err(format!("{LIB} is missing a function")) } else { Ok(f as usize) }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_matches_openvr_h() {
        // openvr.h: pack(8) on Windows, pack(4) on Linux.
        let want = if cfg!(windows) { 64 } else { 60 };
        assert_eq!(std::mem::size_of::<VrEvent>(), want);
        assert_eq!(std::mem::size_of::<Pose>(), 80);
    }

    /// Loads the shipped library and asks for SteamVR: without it running,
    /// it must say no (not crash). `cargo test -- --ignored steamvr_library`.
    #[test]
    #[ignore]
    fn steamvr_library_loads_and_says_no_without_steamvr() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("openvr").join(LIB);
        let get = load(&path).unwrap();
        let init: InitFn = unsafe { std::mem::transmute(get(b"VR_InitInternal\0").unwrap()) };
        let _: ShutdownFn = unsafe { std::mem::transmute(get(b"VR_ShutdownInternal\0").unwrap()) };
        let _: GetIfaceFn = unsafe { std::mem::transmute(get(b"VR_GetGenericInterface\0").unwrap()) };
        let mut err = 0;
        unsafe { init(&mut err, APP_BACKGROUND) };
        assert_ne!(err, 0, "no SteamVR here, so it should refuse");
        println!("SteamVR said no as expected (error {err})");
    }
}

/// Loads OpenVR and connects (only while SteamVR runs), then sets up each
/// job that's wanted. The buzz failing doesn't stop the rest.
pub fn connect(app: &AppHandle, w: Want) -> Result<Api, String> {
    let overlay_app = w.notices || w.buzz;
    let get = load(&app.path().resource_dir().map_err(|e| e.to_string())?.join(LIB))?;
    let init: InitFn = unsafe { std::mem::transmute(get(b"VR_InitInternal\0")?) };
    let shutdown: ShutdownFn = unsafe { std::mem::transmute(get(b"VR_ShutdownInternal\0")?) };
    let iface: GetIfaceFn = unsafe { std::mem::transmute(get(b"VR_GetGenericInterface\0")?) };
    let mut err = 0;
    // Always as a background app first: it fails if SteamVR isn't up, so
    // the overlay connection below can never start SteamVR.
    unsafe { init(&mut err, APP_BACKGROUND) };
    if err != 0 {
        return Err(format!("SteamVR said no (error {err})"));
    }
    if overlay_app {
        unsafe { shutdown() };
        unsafe { init(&mut err, APP_OVERLAY) };
        if err != 0 {
            return Err(format!("SteamVR said no to an overlay (error {err})"));
        }
    }
    let (sys, settings) = match (interface(iface, SYSTEM_VERSION), interface(iface, SETTINGS_VERSION)) {
        (Ok(s), Ok(t)) => (s, t),
        (Err(e), _) | (_, Err(e)) => {
            unsafe { shutdown() };
            return Err(format!("SteamVR is too old (error {e})"));
        }
    };
    let mut api = Api { shutdown, sys, settings, notices: None, input: None };
    if w.buzz {
        match super::buzz::connect(iface) {
            Ok(i) => api.input = Some(i),
            Err(e) => log::warn!("SteamVR: {e}"),
        }
    }
    if w.notices {
        match super::notices::connect(iface) {
            Ok(n) => api.notices = Some(n),
            Err(e) => {
                api.shutdown();
                return Err(e);
            }
        }
    }
    Ok(api)
}
