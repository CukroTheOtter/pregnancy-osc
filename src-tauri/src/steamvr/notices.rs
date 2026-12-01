//! SteamVR notifications (the fallback for notifications in VR, see
//! `vr_notify`), shown from a hidden, empty overlay that only owns them.

use super::api::{self, Api, GetIfaceFn};
use crate::state::Shared;

const OVERLAY_VERSION: &[u8] = b"FnTable:IVROverlay_027\0";
const NOTIFICATIONS_VERSION: &[u8] = b"FnTable:IVRNotifications_002\0";
const OVERLAY_CREATE: usize = 1;
const NOTIFICATIONS_CREATE: usize = 0;
/// EVRNotificationType_Transient, EVRNotificationStyle_None.
const NOTIFICATION_TRANSIENT: i32 = 0;
const NOTIFICATION_STYLE_NONE: i32 = 0;
/// The hidden overlay that owns our notifications.
const NOTICE_OVERLAY_KEY: &[u8] = b"com.pregsys.companion.notices\0";
const NOTICE_OVERLAY_NAME: &[u8] = b"Pregnancy OSC\0";

/// The notifications table and our hidden overlay (overlay mode only).
pub fn connect(iface: GetIfaceFn) -> Result<(*const usize, u64), String> {
    let (overlay, table) = match (api::interface(iface, OVERLAY_VERSION), api::interface(iface, NOTIFICATIONS_VERSION)) {
        (Ok(o), Ok(t)) => (o, t),
        (Err(e), _) | (_, Err(e)) => return Err(format!("SteamVR has no notifications (error {e})")),
    };
    let create: unsafe extern "system" fn(*const u8, *const u8, *mut u64) -> i32 = unsafe { api::f(overlay, OVERLAY_CREATE) };
    let mut handle = 0u64;
    let e = unsafe { create(NOTICE_OVERLAY_KEY.as_ptr(), NOTICE_OVERLAY_NAME.as_ptr(), &mut handle) };
    if e != 0 {
        return Err(format!("SteamVR overlay error {e}"));
    }
    Ok((table, handle))
}

/// Shows a notification in the headset.
fn notify(api: &Api, text: &str) -> Result<(), String> {
    let Some((table, overlay)) = api.notices else { return Err("not connected for notifications".into()) };
    let f: unsafe extern "system" fn(u64, u64, i32, *const u8, i32, *const u8, *mut u32) -> i32 = unsafe { api::f(table, NOTIFICATIONS_CREATE) };
    let text = format!("{}\0", text.replace('\0', ""));
    let mut id = 0u32;
    let err = unsafe { f(overlay, 0, NOTIFICATION_TRANSIENT, text.as_ptr(), NOTIFICATION_STYLE_NONE, std::ptr::null(), &mut id) };
    if err == 0 { Ok(()) } else { Err(format!("SteamVR notification error {err}")) }
}

/// Shows the notices `vr_notify` queued for SteamVR (old ones are dropped).
pub fn show_waiting(shared: &Shared, api: &Api) {
    let waiting: Vec<_> = std::mem::take(&mut *shared.vr_notice_queue.lock().unwrap());
    for (text, at) in waiting {
        if at.elapsed() < crate::vr_notify::STEAMVR_QUEUE_MAX_AGE {
            if let Err(e) = notify(api, &text) {
                log::warn!("SteamVR: {e}");
            }
        }
    }
}
