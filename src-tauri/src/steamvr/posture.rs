//! Your posture from SteamVR's tracking, for "Resting holds off labor" (see
//! `pregsys_core::posture`): where your headset and waist tracker are, and
//! "Set height now". Read only.

use super::api::{Api, CLASS_HMD, CLASS_TRACKER, MAX_DEVICES, PROP_CONTROLLER_TYPE, PROP_REGISTERED_TYPE};
use crate::state::Shared;
use pregsys_core::posture::{MAX_STANDING_M, MIN_STANDING_M};
use std::time::{Duration, Instant};

/// Standing space: the floor is at 0 (moves with playspace movers).
const UNIVERSE_STANDING: i32 = 1;
/// Raw tracking space: the room as set up, before any playspace mover.
const UNIVERSE_RAW: i32 = 2;
/// Looks for the waist tracker (roles can change) this often.
const TRACKERS_EVERY: Duration = Duration::from_secs(5);
/// The saved normal height is updated when a proven one is this much higher.
const SAVE_RISE_M: f32 = 0.02;
/// The headset above the floor while worn: outside this, the floor is wrong.
const FLOOR_SANE: std::ops::RangeInclusive<f32> = 0.2..=2.6;

/// Full-body trackers, and which one is your waist (SteamVR > Manage
/// Trackers saves roles under "trackers", keyed by device path).
fn trackers(api: &Api) -> (u32, Option<usize>) {
    let mut count = 0;
    let mut waist = None;
    for i in 0..MAX_DEVICES {
        if api.class(i) != CLASS_TRACKER {
            continue;
        }
        count += 1;
        let role = api.setting("trackers", &format!("/devices/{}", api.string_prop(i, PROP_REGISTERED_TYPE)));
        let kind = api.string_prop(i, PROP_CONTROLLER_TYPE).to_lowercase();
        if role.contains("Waist") || kind.contains("waist") {
            waist = Some(i);
        }
    }
    (count, waist)
}

/// "Set height automatically" (Settings > Labor and birth > Resting).
fn height_auto(shared: &Shared) -> bool {
    shared.data.lock().unwrap().settings.vr_height_auto
}

/// Your saved standing height above the floor (`VrPosture::seed` checks it).
fn saved_standing(shared: &Shared) -> Option<f32> {
    shared.data.lock().unwrap().vr_standing_m
}

/// Reads your posture each tick.
pub struct PostureReader {
    posture: pregsys_core::posture::VrPosture,
    last_trackers: Instant,
    trackers: (u32, Option<usize>),
    /// The floor's height in raw space (raw minus standing), taken once
    /// (and again after a room setup), so a playspace mover can't shift it.
    floor: Option<f32>,
    saved: Option<f32>,
    ever_worn: bool,
}

impl PostureReader {
    pub fn new(shared: &Shared) -> Self {
        let mut posture = pregsys_core::posture::VrPosture::default();
        posture.set_auto(height_auto(shared));
        Self {
            posture,
            last_trackers: Instant::now() - TRACKERS_EVERY,
            trackers: (0, None),
            floor: None,
            saved: saved_standing(shared),
            ever_worn: false,
        }
    }

    /// Room setup or a standing pose reset: take the floor again.
    pub fn floor_moved(&mut self) {
        self.floor = None;
    }

    /// Once a second: "Forget" and "Set height automatically".
    pub fn check_settings(&mut self, shared: &Shared) {
        // "Forget": learn your height again from here.
        let now_saved = saved_standing(shared);
        if self.saved.is_some() && now_saved.is_none() {
            self.posture = Default::default();
            self.floor = None;
        }
        self.saved = now_saved;
        self.posture.set_auto(height_auto(shared));
    }

    pub fn read(&mut self, shared: &Shared, api: &Api) {
        if self.last_trackers.elapsed() >= TRACKERS_EVERY {
            self.last_trackers = Instant::now();
            self.trackers = trackers(api);
        }
        let poses = api.poses(UNIVERSE_RAW);
        let hmd = (0..MAX_DEVICES).find(|&i| api.class(i) == CLASS_HMD);
        let head = hmd.and_then(|i| poses[i].position());
        // Until SteamVR first says it's on your head, trust it is (some
        // headsets may never say so).
        let in_use = hmd.is_some_and(|i| api.in_use(i));
        self.ever_worn |= in_use;
        let worn = in_use || !self.ever_worn;
        if let (None, Some(i), Some(h), true) = (self.floor, hmd, head, worn) {
            // Raw and standing space only differ by where the floor is (and
            // a turn). A worn headset under the floor or way above it means
            // the room setup's floor is off: no floor, so nothing is saved
            // or seeded (try again next reading).
            if let Some(s) = api.poses(UNIVERSE_STANDING)[i].position().filter(|s| FLOOR_SANE.contains(&s[1])) {
                self.floor = Some(h[1] - s[1]);
                self.posture.set_floor(h[1] - s[1]);
                if let Some(top) = self.saved {
                    self.posture.seed(top);
                }
            }
        }
        let up = hmd.map_or(1.0, |i| poses[i].upright());
        let hip = self.trackers.1.and_then(|i| poses[i].position());
        let now = pregsys_core::now_ms();
        // "Set height now": your headset's height above the floor, right now.
        if let Some(tx) = shared.vr_set_height.lock().unwrap().take() {
            let measured = match (head, self.floor) {
                (None, _) => Err("Your headset isn't being tracked right now.".to_string()),
                _ if !in_use && self.ever_worn => Err("Put your headset on first.".to_string()),
                (_, None) => Err("SteamVR's floor isn't set (or looks wrong), so your height can't be measured. Run Room Setup in SteamVR.".to_string()),
                (Some(h), Some(f)) => {
                    let m = h[1] - f;
                    if (MIN_STANDING_M..=MAX_STANDING_M).contains(&m) {
                        Ok(m)
                    } else {
                        Err(format!("That reads as {m:.2} m above the floor, which can't be right. Check SteamVR's floor (Room Setup)."))
                    }
                }
            };
            if let Ok(m) = measured {
                self.posture.set_height(m);
                self.saved = Some(m);
                shared.data.lock().unwrap().vr_standing_m = Some(m);
                shared.mark_dirty();
            }
            let _ = tx.send(measured);
        }
        let reading = head.map(|h| self.posture.update(h, up, hip, worn, now));
        // Saves your normal height when a higher one is proven. It only
        // goes up (a seated session mustn't lower it); "Forget" resets it.
        if let Some(h) = self.posture.proven_m() {
            if self.saved.is_none_or(|s| h > s + SAVE_RISE_M) {
                self.saved = Some(h);
                shared.data.lock().unwrap().vr_standing_m = Some(h);
                shared.mark_dirty();
            }
        }
        *shared.vr_posture.lock().unwrap() = reading.map(|reading| crate::state::VrPosture {
            reading,
            trackers: self.trackers.0,
            waist: self.trackers.1.is_some(),
            hip_tracked: hip.is_some(),
            at_ms: now,
        });
    }
}
