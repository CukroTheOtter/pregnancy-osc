//! Decides what to send to the avatar, tick by tick. Pure logic: the app
//! feeds it what VRChat says and sends whatever it returns.

use crate::mapping::{Mapping, ParamType, SyncRole};
use crate::fertility;
use crate::labor;
use crate::movement::{self, KickStrength};
use crate::model::AppData;
use crate::timeline::TERM_WEEKS;
use serde::Serialize;
use std::collections::BTreeMap;
use crate::stage::{extra_value, stage_value, ExtraInput, StageInput};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(untagged)]
pub enum ParamValue {
    Float(f32),
    Int(i32),
    Bool(bool),
}

/// One parameter write: full avatar parameter name and value.
#[derive(Debug, Clone, PartialEq)]
pub struct Send {
    pub key: String,
    pub name: String,
    pub value: ParamValue,
}

/// Belly value drift (from the avatar's own clock or the menu) that makes
/// the app snap back.
const DRIFT: f32 = 0.002;
/// Re-send the belly at least this often even if unchanged, so a size set
/// in-game (menu or the avatar's own clock) is put back within a second.
const REFRESH_MS: i64 = 1_000;
/// After an avatar change, nothing is sent for this long: VRChat says the
/// avatar changed before it has finished loading, and values sent too early
/// are lost. Then everything is sent (and the remembered sync values applied).
const SYNC_SETTLE_MS: i64 = 3_000;
/// Everything is sent once more this long after an avatar change, in case it
/// was still loading the first time.
const RESEND_AFTER_MS: i64 = 10_000;
/// While a new avatar loads, VRChat reports its own defaults, which aren't
/// your choice: sync values reported then are ignored, until this long after
/// its parameters show up over OSCQuery...
const SYNC_IGNORE_AFTER_LOAD_MS: i64 = 1_500;
/// ...or this long after the change, if they never do.
const LOAD_CAP_MS: i64 = 30_000;
/// The same parameter list as the last avatar this soon after a change is
/// probably still the old avatar's, so it doesn't count as loaded yet.
const SAME_LIST_MS: i64 = 5_000;
/// Connected with no avatar known yet: wait this long for one (the log or
/// OSCQuery usually says within a few seconds) before sending anyway, so a
/// worn avatar isn't sent "no pregnancy" values. Without OSCQuery or the log
/// it may never be known, so the wait has to end.
const AVATAR_WAIT_MS: i64 = 10_000;
/// A sync value reported in-game is held this long before it's remembered.
/// When you switch, VRChat reports the next avatar's own values a moment
/// BEFORE it says the avatar changed. The log's "Switching" line (written
/// when the switch starts) is the main guard; this hold is the backup for
/// when the log isn't read. The default; Settings > Sync can change it.
pub const SYNC_HOLD_MS: i64 = 2_000;
/// While switching avatars, a saved Hide Belly is sent this often (from the
/// log's "Switching" line until the new avatar has loaded), so the new
/// avatar's belly isn't seen during the wait. Sent too early it's lost, so repeat.
/// A shown belly the app sets is hidden the same way, then shown again once the
/// avatar has loaded and its belly was sent (so it never shows its old saved size).
const HIDE_REPEAT_MS: i64 = 500;
/// After a birth the belly goes down over this long (instead of in one go).
const BIRTH_SHRINK_MS: i64 = 10_000;
/// A pregnancy that ended with a birth this recently gets the slow shrink.
const JUST_BORN_MS: i64 = 15_000;

/// What the driver is holding and waiting for right now (the debug state file).
/// Times are how long until that wait ends.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DriverState {
    pub connected: bool,
    pub avatar_id: Option<String>,
    pub param_count: Option<usize>,
    pub loading: bool,
    pub loading_for_ms: Option<i64>,
    pub sync_ignored: bool,
    pub sends_held_ms: Option<i64>,
    pub sync_ignored_ms: Option<i64>,
    pub resend_ms: Option<i64>,
    pub hide_repeat_ms: Option<i64>,
    pub need_sync: bool,
    pub need_snap: bool,
    pub need_profile: bool,
    pub auto_hide: bool,
    pub hide_forced: bool,
    pub load_hidden: bool,
    pub paused: bool,
    pub belly_up: bool,
    pub held_sync: BTreeMap<String, f64>,
    pub overrides: BTreeMap<String, String>,
    pub last_sent: BTreeMap<String, ParamValue>,
}

/// What happened to a reported parameter value (see [`Driver::on_sync_param`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SyncReport {
    /// Not a sync parameter.
    NotSync,
    /// A new avatar is loading: its own value, not your choice.
    Ignored,
    /// Held, remembered after the hold time unless the avatar changes.
    Held,
    /// Hide Belly changed in-game while the instance hides the belly
    /// (Settings > Safety): not remembered. false = you turned it off (show it here).
    Safety(bool),
}

pub struct Driver {
    mapping: Mapping,
    connected: bool,
    avatar_id: Option<String>,
    /// Parameter names on the current avatar (None = not known, send anyway).
    avatar_params: Option<Vec<String>>,
    last_sent: HashMap<String, ParamValue>,
    last_stage_ms: i64,
    last_rx_stage: Option<f32>,
    need_snap: bool,
    need_profile: bool,
    beat: bool,
    last_beat_ms: i64,
    /// key -> (until_ms, true already sent)
    pulses: HashMap<String, (i64, bool)>,
    /// Custom parameter names for the current avatar (key -> name).
    overrides: BTreeMap<String, String>,
    /// After an avatar change: ignore the new avatar's own sync values until
    /// this time, then send the remembered ones.
    sync_until_ms: Option<i64>,
    /// After an avatar change: in-game sync values aren't remembered until then.
    sync_ignore_until_ms: Option<i64>,
    /// Just connected with no avatar known: nothing is sent until then (or until it's known).
    avatar_wait_until_ms: Option<i64>,
    /// After an avatar change: when it happened, the old avatar's parameter
    /// list, and whether the new one has loaded (its parameters showed up).
    change_ms: i64,
    prev_params: Option<Vec<String>>,
    loading: bool,
    /// When loading started (the switch line or the change): it ends by
    /// LOAD_CAP_MS even if no new parameter list ever shows up.
    load_start_ms: i64,
    /// Sync values reported in-game, waiting to be remembered: name -> (value, when).
    held_sync: BTreeMap<String, (f64, i64)>,
    /// Held sync values dropped by an avatar change (for the debug note).
    dropped_sync: Vec<String>,
    /// Held sync values from before a switch started: remembered right away.
    ready_sync: Vec<(String, f64)>,
    need_sync: bool,
    /// While switching avatars: keep sending a saved Hide Belly until then.
    hide_until_ms: Option<i64>,
    last_hide_ms: i64,
    /// This instance hides the belly (Settings > Safety), whatever Hide Belly says.
    auto_hide: bool,
    /// Hide Belly was sent on by `auto_hide`: put back (to off if never set) when it ends.
    hide_forced: bool,
    /// Hide Belly was sent on while an avatar loads (yours was off): shown
    /// again (your saved value, off if never set) once it has loaded.
    load_hidden: bool,
    /// After an avatar change: when the second full send is due.
    resend_at_ms: Option<i64>,
    /// A belly above 0 was sent for a pregnancy (survives resyncs), so it's
    /// flattened when the pregnancy ends.
    belly_up: bool,
    /// The pregnancy is paused: the belly and extra size are left alone
    /// (set them in-game), and sent again on resume.
    paused: bool,
    /// The belly was changed in-game and is being put back: (game, app).
    snap_back: Option<(f32, f32)>,
    /// Belly movement: when the next kick is due, when the kick parameter
    /// `fetalMovement` goes back to 0.
    next_kick_ms: Option<i64>,
    /// What that wait was picked for: pregnancy, personality, "How often".
    kick_plan: Option<(String, Option<movement::KickMood>, movement::KickFrequency)>,
    kick_reset_ms: Option<i64>,
    /// Kicks sent since the engine last asked (for the kick log), and
    /// whether each came from the debug button.
    kicks_sent: Vec<(KickStrength, bool)>,
    /// Debug: a kick to send on the next tick.
    forced_kick: Option<KickStrength>,
    /// Labor: when the next contraction is due.
    next_contraction_ms: Option<i64>,
    /// Contractions since the last `take_contractions` (Feel it).
    contractions_sent: u32,
    /// The partner was here last tick (their arrival gets a kick).
    partner_was_here: bool,
    /// A WooHoo while pregnant woke the baby up then (`wake_baby`).
    woke_ms: Option<i64>,
    /// That WooHoo was a debug one: the kicks it brings are marked debug.
    woke_debug: bool,
    /// Just born: the belly goes down from (when, belly, extra size).
    birth: Option<(i64, f32, f32)>,
    /// A pregnancy this avatar showed ended while it wasn't worn: VRChat kept
    /// its belly, so flatten it with each full send until the last one after loading.
    flatten_left: bool,
    /// Sends produced by helpers during a tick.
    extra: Vec<Send>,
}

impl Driver {
    pub fn new(mapping: Mapping) -> Self {
        Self {
            mapping,
            connected: false,
            avatar_id: None,
            avatar_params: None,
            last_sent: HashMap::new(),
            last_stage_ms: i64::MIN / 2,
            last_rx_stage: None,
            need_snap: true,
            need_profile: true,
            beat: false,
            last_beat_ms: i64::MIN / 2,
            pulses: HashMap::new(),
            overrides: BTreeMap::new(),
            sync_until_ms: None,
            sync_ignore_until_ms: None,
            avatar_wait_until_ms: None,
            change_ms: 0,
            prev_params: None,
            loading: false,
            load_start_ms: 0,
            held_sync: BTreeMap::new(),
            dropped_sync: Vec::new(),
            ready_sync: Vec::new(),
            need_sync: true,
            hide_until_ms: None,
            last_hide_ms: i64::MIN / 2,
            auto_hide: false,
            hide_forced: false,
            load_hidden: false,
            resend_at_ms: None,
            belly_up: false,
            paused: false,
            snap_back: None,
            next_kick_ms: None,
            kick_plan: None,
            kick_reset_ms: None,
            kicks_sent: Vec::new(),
            forced_kick: None,
            next_contraction_ms: None,
            contractions_sent: 0,
            partner_was_here: false,
            woke_ms: None,
            woke_debug: false,
            birth: None,
            flatten_left: false,
            extra: Vec::new(),
        }
    }

    pub fn mapping(&self) -> &Mapping {
        &self.mapping
    }

    pub fn set_mapping(&mut self, m: Mapping) {
        self.mapping = m;
        self.resync();
    }

    pub fn avatar_id(&self) -> Option<&str> {
        self.avatar_id.as_deref()
    }

    pub fn connected(&self) -> bool {
        self.connected
    }


    /// Force a full re-send on the next tick (settings changed, etc.).
    pub fn resync(&mut self) {
        self.need_snap = true;
        self.need_profile = true;
        self.need_sync = true;
        self.last_sent.clear();
    }

    /// A sync parameter changed in-game. It's held for a moment, then
    /// remembered (see [`Driver::take_sync_saves`]).
    pub fn on_sync_param(&mut self, name: &str, v: f32, now_ms: i64) -> SyncReport {
        // Never treat an app parameter (or this avatar's custom name for one) as sync.
        if self.overrides.values().any(|n| n == name) {
            return SyncReport::NotSync;
        }
        let Some(def) = self.mapping.sync_def(name) else { return SyncReport::NotSync };
        if self.sync_ignored(now_ms) {
            return SyncReport::Ignored;
        }
        if self.auto_hide && def.role == Some(SyncRole::HideBelly) {
            return SyncReport::Safety(v > 0.5);
        }
        let value = match def.kind {
            ParamType::Bool => (v > 0.5) as i32 as f64,
            ParamType::Int => v.round() as f64,
            ParamType::Float => v as f64,
        };
        self.held_sync.insert(name.to_string(), (value, now_ms));
        SyncReport::Held
    }

    /// This instance hides the belly (or not): sent on the next tick, never saved.
    pub fn set_auto_hide(&mut self, on: bool) {
        if on != self.auto_hide {
            self.auto_hide = on;
            self.need_sync = true;
            self.last_hide_ms = i64::MIN / 2;
        }
    }

    /// The belly is hidden by the instance (Settings > Safety).
    pub fn auto_hide(&self) -> bool {
        self.auto_hide
    }

    /// Forget an in-game change still held for this parameter (it was set in the app since).
    pub fn drop_held_sync(&mut self, name: &str) {
        self.held_sync.remove(name);
        self.ready_sync.retain(|(n, _)| n != name);
    }

    /// Held sync values old enough to be your choice: remember these.
    pub fn take_sync_saves(&mut self, now_ms: i64, hold_ms: i64) -> Vec<(String, f64)> {
        let ready: Vec<String> = self.held_sync.iter().filter(|(_, (_, t))| now_ms - t >= hold_ms).map(|(n, _)| n.clone()).collect();
        let mut out = std::mem::take(&mut self.ready_sync);
        out.extend(ready.into_iter().filter_map(|n| self.held_sync.remove(&n).map(|(v, _)| (n, v))));
        out
    }

    /// The log says you started switching avatars at `at_ms`. Values reported
    /// before that are yours (remembered now); from then until the new avatar
    /// has loaded, reported values are its own, however long it takes.
    pub fn on_switch_start(&mut self, at_ms: i64, now_ms: i64) {
        if self.change_ms >= at_ms {
            return; // the avatar change already came in
        }
        for (name, (v, t)) in std::mem::take(&mut self.held_sync) {
            if t < at_ms {
                self.ready_sync.push((name, v));
            } else {
                self.dropped_sync.push(name);
            }
        }
        self.loading = true;
        self.load_start_ms = now_ms;
        self.sync_ignore_until_ms = Some(now_ms + LOAD_CAP_MS);
        self.hide_until_ms = Some(now_ms + LOAD_CAP_MS);
    }

    /// Sync values dropped by the last avatar change (they were its values, not yours).
    pub fn take_sync_dropped(&mut self) -> Vec<String> {
        std::mem::take(&mut self.dropped_sync)
    }

    pub fn set_connected(&mut self, c: bool) {
        if c && !self.connected {
            self.resync();
        }
        self.connected = c;
    }

    /// Just connected: if no avatar is known yet, hold off for a moment (see `AVATAR_WAIT_MS`).
    pub fn wait_for_avatar(&mut self, now_ms: i64) {
        if self.avatar_id.is_none() {
            self.avatar_wait_until_ms = Some(now_ms + AVATAR_WAIT_MS);
        }
    }

    /// The avatar turned out not to be worn, and there's none to go back to.
    pub fn forget_avatar(&mut self) {
        self.avatar_id = None;
        self.avatar_params = None;
        self.loading = false;
        self.sync_until_ms = None;
        self.sync_ignore_until_ms = None;
        self.hide_until_ms = None;
        self.resend_at_ms = None;
        self.resync();
    }

    pub fn on_avatar_change(&mut self, id: &str, now_ms: i64) {
        if self.avatar_id.as_deref() != Some(id) {
            // The birth's belly going down was the old avatar's, not this one's.
            self.birth = None;
            self.flatten_left = false;
        }
        self.sync_until_ms = Some(now_ms + SYNC_SETTLE_MS);
        self.sync_ignore_until_ms = Some(now_ms + LOAD_CAP_MS);
        self.hide_until_ms = Some(now_ms + LOAD_CAP_MS);
        self.dropped_sync.extend(std::mem::take(&mut self.held_sync).into_keys());
        // The app never set a belly on this avatar, so there's nothing to flatten
        // (an avatar without a pregnancy keeps its own belly).
        self.belly_up = false;
        self.change_ms = now_ms;
        self.loading = true;
        self.load_start_ms = now_ms;
        self.resend_at_ms = Some(now_ms + RESEND_AFTER_MS);
        self.avatar_id = Some(id.to_string());
        self.prev_params = self.avatar_params.take().or(self.prev_params.take());
        self.last_rx_stage = None;
        self.connected = true;
        self.resync();
    }

    /// The avatar just switched to still has the belly of a pregnancy that
    /// ended (see `actions::belly_left_behind`): flatten it once it's loaded.
    pub fn flatten_left_belly(&mut self) {
        self.flatten_left = true;
    }

    /// Avatar parameter list from OSCQuery, with current values when known.
    /// Returns false while it still looks like the old avatar's list.
    pub fn set_avatar_params(&mut self, params: Vec<(String, Option<f32>)>, now_ms: i64) -> bool {
        let names: Vec<String> = params.iter().map(|(n, _)| n.clone()).collect();
        if self.loading {
            if self.prev_params.as_ref() == Some(&names) && now_ms - self.change_ms < SAME_LIST_MS {
                return false;
            }
            // Loaded: its defaults are reported around now, so keep ignoring them
            // a moment longer, then send everything once more.
            self.loading = false;
            let until = now_ms + SYNC_IGNORE_AFTER_LOAD_MS;
            self.sync_ignore_until_ms = Some(until);
            self.hide_until_ms = Some(until);
            self.resend_at_ms = self.resend_at_ms.max(Some(until));
        }
        for (name, v) in &params {
            if let (Some("stage"), Some(v)) = (self.mapping.key_for_name(name), v) {
                self.last_rx_stage = Some(*v);
            }
        }
        self.avatar_params = Some(names);
        // VRChat now lists this avatar's parameters, so it's (nearly) loaded: send everything again.
        self.resync();
        true
    }

    /// A new avatar is loading (its parameters haven't shown up yet).
    pub fn loading(&self) -> bool {
        self.loading
    }

    /// In-game sync values are being ignored right now (a new avatar is loading).
    pub fn sync_ignored(&self, now_ms: i64) -> bool {
        self.sync_until_ms.is_some_and(|t| now_ms < t) || self.sync_ignore_until_ms.is_some_and(|t| now_ms < t)
    }

    /// A snapshot for the debug state file.
    pub fn debug_state(&self, now_ms: i64) -> DriverState {
        let left = |until: Option<i64>| until.map(|t| t - now_ms).filter(|&ms| ms > 0);
        DriverState {
            connected: self.connected,
            avatar_id: self.avatar_id.clone(),
            param_count: self.avatar_params.as_ref().map(Vec::len),
            loading: self.loading,
            loading_for_ms: self.loading.then_some(now_ms - self.load_start_ms),
            sync_ignored: self.sync_ignored(now_ms),
            sends_held_ms: left(self.sync_until_ms),
            sync_ignored_ms: left(self.sync_ignore_until_ms),
            resend_ms: left(self.resend_at_ms),
            hide_repeat_ms: left(self.hide_until_ms),
            need_sync: self.need_sync,
            need_snap: self.need_snap,
            need_profile: self.need_profile,
            auto_hide: self.auto_hide,
            hide_forced: self.hide_forced,
            load_hidden: self.load_hidden,
            paused: self.paused,
            belly_up: self.belly_up,
            held_sync: self.held_sync.iter().map(|(name, (v, _))| (name.clone(), *v)).collect(),
            overrides: self.overrides.clone(),
            last_sent: self.last_sent.iter().map(|(k, v)| (k.clone(), *v)).collect(),
        }
    }

    /// The worn avatar has this parameter (or its list isn't known yet).
    pub fn has_param(&self, key: &str) -> bool {
        self.name_for(key).is_some()
    }

    /// The worn avatar is known to have this parameter (its list has been read).
    pub fn knows_param(&self, key: &str) -> bool {
        self.avatar_params.is_some() && self.name_for(key).is_some()
    }

    pub fn avatar_param_names(&self) -> Option<&[String]> {
        self.avatar_params.as_deref()
    }

    /// A parameter value VRChat reported. `pregnant` = the app currently has
    /// a pregnancy for this avatar; `hold_flat` = grace period, keep the belly at 0.
    pub fn on_param(&mut self, name: &str, v: f32, pregnant: bool, hold_flat: bool) {
        match self.mapping.key_for_name(name) {
            Some("stage") => {
                self.last_rx_stage = Some(v);
                if hold_flat && v.abs() > DRIFT {
                    // The avatar's own system started a belly: flatten it again.
                    self.need_snap = true;
                }
                if pregnant {
                    if let Some(ParamValue::Float(sent)) = self.last_sent.get("stage") {
                        if (v - sent).abs() > DRIFT {
                            self.need_snap = true;
                            if !self.paused {
                                self.snap_back = Some((v, *sent));
                            }
                        }
                    }
                }
            }
            // Extra size is held just like the belly.
            Some("bellyExtra") if pregnant || hold_flat => {
                if let Some(ParamValue::Float(sent)) = self.last_sent.get("bellyExtra") {
                    if (v - sent).abs() > DRIFT {
                        self.need_snap = true;
                    }
                }
            }
            _ => {}
        }
    }

    /// The last in-game belly change being put back, if any: (game, app).
    pub fn take_snap_back(&mut self) -> Option<(f32, f32)> {
        self.snap_back.take()
    }

    /// Debug: send a kick of this strength right away.
    pub fn kick_now(&mut self, s: KickStrength) {
        self.forced_kick = Some(s);
    }

    /// Kicks sent since the last call (newest last), true = the debug button.
    pub fn take_kicks(&mut self) -> Vec<(KickStrength, bool)> {
        std::mem::take(&mut self.kicks_sent)
    }

    /// Contractions since the last call (Feel it).
    pub fn take_contractions(&mut self) -> u32 {
        std::mem::take(&mut self.contractions_sent)
    }

    /// Starts a short true-then-false pulse on an event parameter.
    pub fn pulse(&mut self, key: &str, now_ms: i64, duration_ms: i64) {
        self.pulses.insert(key.to_string(), (now_ms + duration_ms, false));
    }

    /// Real parameter name to use for a key on this avatar, if any.
    fn name_for(&self, key: &str) -> Option<String> {
        // This avatar's own name for the parameter wins.
        if let Some(n) = self.overrides.get(key).filter(|n| !n.trim().is_empty()) {
            return Some(n.clone());
        }
        let def = self.mapping.get(key)?;
        match &self.avatar_params {
            Some(list) => self.mapping.resolve(key, list).map(str::to_string),
            // Parameter list unknown (no OSCQuery): VRChat ignores names the avatar lacks.
            None => Some(def.name.clone()),
        }
    }

    fn push(&mut self, out: &mut Vec<Send>, key: &str, value: ParamValue, force: bool) {
        if !force && self.last_sent.get(key) == Some(&value) {
            return;
        }
        if let Some(name) = self.name_for(key) {
            self.last_sent.insert(key.to_string(), value);
            out.push(Send { key: key.to_string(), name, value });
        }
    }

    /// The Hide Belly sync parameter, if the app may send it on this avatar.
    fn hide_name(&self) -> Option<String> {
        let def = self.mapping.sync_role(SyncRole::HideBelly)?;
        (!self.mapping.is_app_param(&def.name) && !self.overrides.values().any(|n| *n == def.name)).then(|| def.name.clone())
    }

    /// The app sets this avatar's belly (so it would snap from its saved size).
    fn sets_belly(&self, data: &AppData) -> bool {
        let aid = self.avatar_id.as_deref();
        let preg = data.current_pregnancy(aid);
        preg.is_some_and(|p| !p.timeline.is_paused()) || (preg.is_none() && data.pending_for(aid).is_some()) || self.flatten_left
    }

    /// The belly is hidden: Hide Belly is on, Settings > Safety hides it here,
    /// or the avatar is still loading. No kicks then (they'd show on a hidden belly).
    fn belly_hidden(&self, data: &AppData) -> bool {
        let saved = self.mapping.sync_role(SyncRole::HideBelly).and_then(|def| data.sync_values.get(&def.name));
        self.auto_hide || self.load_hidden || saved.is_some_and(|&v| v > 0.5)
    }

    /// Hide Belly is hidden while the avatar loads and shown again after (see `load_hidden`).
    pub fn load_hidden(&self) -> bool {
        self.load_hidden
    }

    /// Sends Hide Belly = true, if that's the saved sync value (or the instance
    /// hides it, or it's hidden while the avatar loads).
    fn push_hide(&mut self, out: &mut Vec<Send>, data: &AppData) {
        let Some(def) = self.mapping.sync_role(SyncRole::HideBelly) else { return };
        if self.mapping.is_app_param(&def.name) || self.overrides.values().any(|n| *n == def.name) {
            return;
        }
        if self.auto_hide || self.load_hidden || data.sync_values.get(&def.name).is_some_and(|&v| v > 0.5) {
            self.hide_forced |= self.auto_hide;
            out.push(Send { key: format!("sync:{}", def.name), name: def.name.clone(), value: ParamValue::Bool(true) });
        }
    }

    fn stage_for(&self, data: &AppData, now_ms: i64) -> f32 {
        let aid = self.avatar_id.as_deref();
        let (_, scale, _) = data.belly_settings(aid);
        let progress = data.current_pregnancy(aid).map(|p| p.timeline.progress(now_ms));
        stage_value(StageInput { progress, belly_scale: scale })
    }

    pub fn tick(&mut self, now_ms: i64, data: &AppData) -> Vec<Send> {
        let mut out = Vec::new();
        // A switch with no new parameter list (the same avatar again, or a
        // switch that didn't go through): stop waiting after the cap.
        if self.loading && now_ms - self.load_start_ms >= LOAD_CAP_MS {
            self.loading = false;
        }
        if !self.connected {
            return out;
        }
        // Switching avatars with the belly hidden: keep it hidden while it loads.
        // Hidden by the instance: right away, even mid-load.
        let switching = self.hide_until_ms.is_some_and(|t| now_ms < t);
        // Shown, but the app sets it: hide it too, or it shows at the avatar's
        // own saved size until the app's belly lands.
        if switching && !self.load_hidden && !self.auto_hide && self.sets_belly(data) {
            if let Some(name) = self.hide_name() {
                if data.sync_values.get(&name).is_none_or(|&v| v <= 0.5) {
                    self.load_hidden = true;
                    self.last_hide_ms = i64::MIN / 2;
                }
            }
        }
        let hide_now = self.auto_hide && !self.hide_forced;
        if (hide_now || switching) && now_ms - self.last_hide_ms >= HIDE_REPEAT_MS {
            self.last_hide_ms = now_ms;
            self.push_hide(&mut out, data);
        }
        // A new avatar is still loading: wait, then send everything.
        if let Some(t) = self.sync_until_ms {
            if now_ms < t {
                return out;
            }
        }
        // Don't know the avatar yet: "no pregnancy" values could land on a pregnant one.
        if self.avatar_id.is_none() && self.avatar_wait_until_ms.is_some_and(|t| now_ms < t) {
            return out;
        }
        if self.resend_at_ms.is_some_and(|t| now_ms >= t) {
            self.resend_at_ms = None;
            self.resync();
        }
        let aid = self.avatar_id.clone();
        let preg = data.current_pregnancy(aid.as_deref());
        let paused = preg.is_some_and(|p| p.timeline.is_paused());
        if paused != self.paused {
            self.paused = paused;
            if !paused {
                self.resync();
            }
        }
        // Names for parameters the app no longer has (an old `kickRequest`) are ignored.
        let overrides: BTreeMap<String, String> = aid
            .as_deref()
            .and_then(|a| data.avatars.get(a))
            .map(|p| p.param_names.iter().filter(|(k, _)| self.mapping.parameters.contains_key(*k)).map(|(k, v)| (k.clone(), v.clone())).collect())
            .unwrap_or_default();
        if overrides != self.overrides {
            self.overrides = overrides;
            self.resync();
        }

        // App-active flag and heartbeat.
        if now_ms - self.last_beat_ms >= self.mapping.heartbeat.interval_ms as i64 {
            self.last_beat_ms = now_ms;
            self.beat = !self.beat;
            self.push(&mut out, "appActive", ParamValue::Bool(true), true);
            let b = self.beat;
            self.push(&mut out, "appHeartbeat", ParamValue::Bool(b), true);
        }

        // Sync parameters follow you onto every avatar, once it has loaded.
        if self.need_sync && self.sync_until_ms.is_none_or(|t| now_ms >= t) {
            self.need_sync = false;
            self.sync_until_ms = None;
            for def in self.mapping.sync.clone() {
                if self.mapping.is_app_param(&def.name) || self.overrides.values().any(|n| *n == def.name) {
                    continue;
                }
                let saved = data.sync_values.get(&def.name).copied();
                // The instance hides the belly; when it stops, your own Hide Belly comes back.
                let v = match def.role {
                    Some(SyncRole::HideBelly) if self.auto_hide => Some(1.0),
                    // Hidden while it loads: shown once it has (below).
                    Some(SyncRole::HideBelly) if self.load_hidden => None,
                    Some(SyncRole::HideBelly) if std::mem::take(&mut self.hide_forced) => Some(saved.unwrap_or(0.0)),
                    _ => saved,
                };
                let Some(v) = v else { continue };
                self.hide_forced |= def.role == Some(SyncRole::HideBelly) && self.auto_hide;
                let value = match def.kind {
                    ParamType::Bool => ParamValue::Bool(v > 0.5),
                    ParamType::Int => ParamValue::Int(v.round() as i32),
                    ParamType::Float => ParamValue::Float(v as f32),
                };
                out.push(Send { key: format!("sync:{}", def.name), name: def.name.clone(), value });
            }
        }

        // The baby was just born: the belly goes down over a few seconds.
        if preg.is_none() && self.birth.is_none() && self.belly_up && just_born(data, now_ms) {
            let last_f = |k: &str| match self.last_sent.get(k) {
                Some(ParamValue::Float(f)) => Some(*f),
                _ => None,
            };
            self.birth = Some((now_ms, last_f("stage").unwrap_or(1.0), last_f("bellyExtra").unwrap_or(0.0)));
        }

        // Optional extras: only sent when changed.
        let force = self.need_profile;
        let labor = match (self.birth, preg.and_then(|p| p.labor.as_ref())) {
            (Some(_), _) => labor::BORN_VALUE,
            (None, Some(l)) if labor::shown(l, &data.settings.labor) => l.phase.value(),
            _ => 0,
        };
        self.push(&mut out, "labor", ParamValue::Int(labor), force);
        // The real count from the start, even before the app reveals it
        // (week 12), so the avatar can use it any time.
        let count = preg.map_or(0, |p| p.baby_count as i32);
        self.push(&mut out, "babyCount", ParamValue::Int(count), force);
        let waiting = preg.is_none() && data.pending_for(aid.as_deref()).is_some();
        self.push(&mut out, "waiting", ParamValue::Bool(waiting), force);
        let level = fertility::level_now(data, aid.as_deref(), now_ms) as i32;
        self.push(&mut out, "fertileLevel", ParamValue::Int(level), force);
        // Extra size: twins and more, and going overdue.
        let extra = preg.map_or(0.0, |p| {
            extra_value(ExtraInput {
                progress: p.timeline.progress(now_ms),
                babies: p.baby_count,
                litter: p.litter,
                multiples: data.settings.bigger_for_multiples,
                overdue: data.settings.grow_when_overdue,
                max_overdue_fraction: self.mapping.overdue.max_overdue_fraction,
            })
        });
        let last_extra = match self.last_sent.get("bellyExtra") {
            Some(ParamValue::Float(f)) => Some(*f),
            _ => None,
        };
        let extra_changed = last_extra.is_none_or(|l| (extra - l).abs() >= self.mapping.min_stage_change as f32 || (extra == 0.0 && l != 0.0));
        // Pregnant or waiting: it's sent with the belly below. Paused: left
        // alone. Just born: it goes down with the belly.
        if preg.is_none() && self.birth.is_none() && !waiting && (force || extra_changed) {
            self.push(&mut out, "bellyExtra", ParamValue::Float(extra), force);
        }
        self.need_profile = false;

        // The belly.
        let stage = self.stage_for(data, now_ms);
        let last = match self.last_sent.get("stage") {
            Some(ParamValue::Float(f)) => Some(*f),
            _ => None,
        };
        if let Some((t0, belly, extra)) = self.birth {
            let left = 1.0 - ((now_ms - t0) as f32 / BIRTH_SHRINK_MS as f32).clamp(0.0, 1.0);
            self.push(&mut out, "stage", ParamValue::Float(belly * left), true);
            self.push(&mut out, "bellyExtra", ParamValue::Float(extra * left), true);
            self.last_stage_ms = now_ms;
            if left <= 0.0 {
                self.birth = None;
                self.belly_up = false;
                self.push(&mut out, "labor", ParamValue::Int(0), true);
            }
        } else if paused {
            // Paused: leave the belly alone.
        } else if preg.is_some() {
            let changed = last.is_none_or(|l| (stage - l).abs() >= self.mapping.min_stage_change as f32);
            let due = now_ms - self.last_stage_ms >= self.mapping.send_interval_ms as i64;
            let stale = now_ms - self.last_stage_ms >= REFRESH_MS;
            if self.need_snap || ((changed || extra_changed) && due) || stale {
                self.push(&mut out, "stage", ParamValue::Float(stage), true);
                self.push(&mut out, "bellyExtra", ParamValue::Float(extra), true);
                self.last_stage_ms = now_ms;
                self.need_snap = false;
                self.belly_up = true;
            }
        } else if data.pending_for(aid.as_deref()).is_some() {
            // Grace period: hold the belly flat until the reveal.
            if self.need_snap || last != Some(0.0) || now_ms - self.last_stage_ms >= REFRESH_MS {
                self.push(&mut out, "stage", ParamValue::Float(0.0), true);
                self.push(&mut out, "bellyExtra", ParamValue::Float(0.0), true);
                self.last_stage_ms = now_ms;
                self.need_snap = false;
            }
        } else if self.flatten_left && self.need_snap {
            // A belly left from an ended pregnancy: sent with each full send
            // (values sent while the avatar loads can be lost), the last time after loading.
            self.push(&mut out, "stage", ParamValue::Float(0.0), true);
            self.last_stage_ms = now_ms;
            self.need_snap = false;
            if self.resend_at_ms.is_none() && !self.loading {
                self.flatten_left = false;
            }
        } else if self.belly_up || last.is_some_and(|l| l > 0.0) {
            // Pregnancy ended (birth) or removed: flatten once, then leave the belly alone.
            self.push(&mut out, "stage", ParamValue::Float(0.0), true);
            self.last_stage_ms = now_ms;
            self.belly_up = false;
        }

        // Hidden while it loaded: loaded, and its belly sent (this tick at the
        // latest, just above), so show it again.
        if self.load_hidden && !switching {
            self.load_hidden = false;
            if let (Some(name), false) = (self.hide_name(), self.auto_hide) {
                let v = data.sync_values.get(&name).is_some_and(|&v| v > 0.5);
                out.push(Send { key: format!("sync:{name}"), name, value: ParamValue::Bool(v) });
            }
        }

        // Belly movement.
        self.tick_kicks(now_ms, data, preg);

        out.append(&mut self.extra);

        // Event pulses.
        let keys: Vec<String> = self.pulses.keys().cloned().collect();
        for k in keys {
            let (until, sent) = self.pulses[&k];
            if !sent {
                self.push(&mut out, &k, ParamValue::Bool(true), true);
                self.pulses.insert(k.clone(), (until, true));
            } else if now_ms >= until {
                self.push(&mut out, &k, ParamValue::Bool(false), true);
                self.pulses.remove(&k);
            }
        }
        out
    }

    fn send_kick(&mut self, out_now_ms: i64, s: KickStrength) -> Option<Send> {
        let hold = crate::mapping::KICK_HOLD_MS;
        let name = self.name_for("fetalMovement")?;
        self.kick_reset_ms = Some(out_now_ms + hold);
        self.kicks_sent.push((s, false));
        Some(Send { key: "fetalMovement".into(), name, value: ParamValue::Int(crate::mapping::kick_code(s)) })
    }

    fn send_contraction(&mut self, now_ms: i64) -> Option<Send> {
        let name = self.name_for("fetalMovement")?;
        self.kick_reset_ms = Some(now_ms + labor::CONTRACTION_MS);
        Some(Send { key: "fetalMovement".into(), name, value: ParamValue::Int(crate::mapping::CONTRACTION_CODE) })
    }

    /// A WooHoo while pregnant (given or received): the baby wakes up, kicks
    /// in a few seconds, and stays busy for `movement::WAKE_MS`.
    pub fn wake_baby(&mut self, now_ms: i64, debug: bool) {
        self.woke_ms = Some(now_ms);
        self.woke_debug = debug;
        self.next_kick_ms = Some(now_ms + 3_000 + (7_000.0 * fertility::roll()) as i64);
    }

    /// Whether the baby is still awake from a WooHoo (for the Movement card).
    pub fn awake_until(&self) -> Option<i64> {
        self.woke_ms.map(|w| w + movement::WAKE_MS)
    }

    fn tick_kicks(&mut self, now_ms: i64, data: &AppData, preg: Option<&crate::model::Pregnancy>) -> Option<()> {
        // The partner being here makes the baby busier (if that's on).
        let boost = data.settings.kicks_with_partner && preg.and_then(|p| labor::partner_here(data, p, now_ms)) == Some(true);
        if boost && !self.partner_was_here && preg.is_some_and(|p| p.labor.is_none()) {
            // They just arrived: a little kick soon.
            self.next_kick_ms = Some(now_ms + 5_000 + (15_000.0 * fertility::roll()) as i64);
        }
        self.partner_was_here = boost;
        // A pending reset back to 0 comes first.
        if let Some(t) = self.kick_reset_ms {
            if now_ms >= t {
                self.kick_reset_ms = None;
                let name = self.name_for("fetalMovement")?;
                self.extra.push(Send { key: "fetalMovement".into(), name, value: ParamValue::Int(0) });
            }
            return Some(());
        }
        // Belly hidden: no kicks or contractions (a paused pregnancy still
        // kicks; a hidden belly doesn't). They start again once it shows.
        if self.belly_hidden(data) {
            self.forced_kick = None;
            self.next_kick_ms = None;
            self.next_contraction_ms = None;
            return None;
        }
        if let Some(s) = self.forced_kick.take() {
            if let Some(k) = self.send_kick(now_ms, s) {
                self.extra.push(k);
                if let Some(last) = self.kicks_sent.last_mut() {
                    last.1 = true;
                }
            }
            return Some(());
        }
        let s = &data.settings;
        let p = preg?;
        // In labor: contractions instead of kicks (quiet early labor keeps kicking).
        if let Some(l) = p.labor.as_ref().filter(|l| labor::shown(l, &s.labor)) {
            self.next_kick_ms = None;
            if l.paused || p.timeline.is_paused() {
                self.next_contraction_ms = None;
                return None;
            }
            let gap = l.contraction_gap_ms(s.labor.minutes, boost);
            let due = *self.next_contraction_ms.get_or_insert(now_ms + gap);
            if now_ms >= due {
                self.next_contraction_ms = Some(now_ms + gap);
                self.contractions_sent += 1;
                if let Some(c) = self.send_contraction(now_ms) {
                    self.extra.push(c);
                }
            }
            return Some(());
        }
        self.next_contraction_ms = None;
        // A paused pregnancy still kicks: only its clock (and the belly) stops.
        // Eggs kick too, if the avatar has FetalMovement (`send_kick` skips
        // avatars without it).
        if !s.kicks {
            self.next_kick_ms = None;
            return None;
        }
        let week = p.timeline.progress(now_ms) * TERM_WEEKS;
        if week < movement::FIRST_KICK_WEEK {
            self.next_kick_ms = None;
            return None;
        }
        // Busier with the partner here (twice as often) or just after a
        // WooHoo (three times), and stronger; the baby's personality and its
        // busy or quiet spells on top.
        let awake = self.woke_ms.is_some_and(|w| now_ms < w + movement::WAKE_MS);
        let busy = if awake { 3.0 } else if boost { 2.0 } else { 1.0 };
        let mood = s.kick_moods.then(|| p.kick_mood());
        let rate = busy * mood.map_or(1.0, |m| m.rate() * movement::spell(&p.id, now_ms));
        // Another personality or "How often": the old wait no longer fits.
        let plan = (p.id.clone(), mood, s.kick_frequency);
        if self.kick_plan.as_ref() != Some(&plan) {
            if self.kick_plan.replace(plan).is_some() {
                self.next_kick_ms = None;
            }
        }
        let delay = || (movement::next_kick_delay_ms(s.kick_frequency, p.baby_count, fertility::roll()) as f64 / rate) as i64;
        let due = *self.next_kick_ms.get_or_insert_with(|| now_ms + delay());
        if now_ms < due {
            return Some(());
        }
        self.next_kick_ms = Some(now_ms + delay());
        let mut roll = fertility::roll().powf(mood.map_or(1.0, |m| m.strength_bend()));
        if boost || awake {
            roll = roll.sqrt();
        }
        let strength = movement::pick_strength(week, s.allowed_kicks, roll)?;
        if let Some(k) = self.send_kick(now_ms, strength) {
            self.extra.push(k);
            // Woken by a debug WooHoo: not a real kick for achievements.
            if awake && self.woke_debug {
                if let Some(last) = self.kicks_sent.last_mut() {
                    last.1 = true;
                }
            }
        }
        Some(())
    }

    /// On exit: final belly value, then release the app-active flag.
    pub fn handoff(&mut self, now_ms: i64, data: &AppData) -> Vec<Send> {
        let mut out = Vec::new();
        if !self.connected {
            return out;
        }
        if data.current_pregnancy(self.avatar_id.as_deref()).is_some() {
            let s = self.stage_for(data, now_ms);
            self.push(&mut out, "stage", ParamValue::Float(s), true);
        }
        for (k, _) in std::mem::take(&mut self.pulses) {
            self.push(&mut out, &k, ParamValue::Bool(false), true);
        }
        self.push(&mut out, "appActive", ParamValue::Bool(false), true);
        out
    }
}

/// A pregnancy just ended with a birth (the belly goes down slowly).
fn just_born(data: &AppData, now_ms: i64) -> bool {
    data.pregnancies.iter().any(|p| p.born && p.ended_ms.is_some_and(|e| (0..JUST_BORN_MS).contains(&(now_ms - e))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Pregnancy, SyncScope};
    use crate::mapping::ParamDef;
    use crate::timeline::{DurationMode, Timeline, DAY_MS};

    const T0: i64 = 1_700_000_000_000;

    #[test]
    fn nothing_is_sent_while_waiting_to_learn_the_avatar() {
        let mut d = Driver::new(Mapping::default());
        d.set_connected(true);
        d.wait_for_avatar(T0);
        let data = AppData::new();
        assert!(d.tick(T0, &data).is_empty());
        assert!(d.tick(T0 + AVATAR_WAIT_MS - 1, &data).is_empty());
        // It never showed up (no OSCQuery, no log): send anyway.
        assert!(!d.tick(T0 + AVATAR_WAIT_MS, &data).is_empty());
    }

    #[test]
    fn learning_the_avatar_ends_the_wait() {
        let mut d = Driver::new(Mapping::default());
        d.set_connected(true);
        d.wait_for_avatar(T0);
        let data = AppData::new();
        assert!(d.tick(T0, &data).is_empty());
        d.on_avatar_change("avtr_x", T0 + 1_000);
        assert!(!d.tick(T0 + 1_000 + SYNC_SETTLE_MS, &data).is_empty(), "the usual settle, then everything");
    }

    #[test]
    fn a_known_avatar_never_waits() {
        let mut d = Driver::new(Mapping::default());
        d.set_connected(true);
        d.on_avatar_change("avtr_x", T0);
        d.wait_for_avatar(T0 + SYNC_SETTLE_MS);
        assert!(!d.tick(T0 + SYNC_SETTLE_MS, &AppData::new()).is_empty());
    }

    #[test]
    fn an_instance_hides_the_belly_even_during_the_wait() {
        let mut d = Driver::new(Mapping::default());
        d.set_connected(true);
        d.wait_for_avatar(T0);
        d.set_auto_hide(true);
        let out = d.tick(T0, &AppData::new());
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].value, ParamValue::Bool(true));
    }

    #[test]
    fn forgetting_the_avatar_goes_back_to_not_knowing() {
        let mut d = Driver::new(Mapping::default());
        d.set_connected(true);
        d.on_avatar_change("avtr_x", T0);
        d.forget_avatar();
        assert_eq!(d.avatar_id(), None);
        assert!(!d.loading() && !d.sync_ignored(T0));
    }

    #[test]
    fn debug_state_shows_what_a_new_avatar_waits_for() {
        let mut d = Driver::new(Mapping::default());
        d.set_connected(true);
        d.on_avatar_change("avtr_x", T0);
        let s = d.debug_state(T0 + 1_000);
        assert_eq!(s.avatar_id.as_deref(), Some("avtr_x"));
        assert!(s.loading);
        assert_eq!(s.loading_for_ms, Some(1_000));
        assert_eq!(s.sends_held_ms, Some(SYNC_SETTLE_MS - 1_000));
        // A wait that's over isn't shown.
        assert_eq!(d.debug_state(T0 + SYNC_SETTLE_MS).sends_held_ms, None);
    }

    fn data_pregnant() -> AppData {
        let mut d = AppData::new();
        d.pregnancies.push(Pregnancy {
            id: "p".into(),
            timeline: Timeline::new(T0, DurationMode::Realtime, 1.0, None),
            ..Default::default()
        });
        d.active_pregnancy_id = Some("p".into());
        d
    }

    fn names(v: &[Send]) -> Vec<&str> {
        v.iter().map(|s| s.key.as_str()).collect()
    }

    fn stage_of(v: &[Send]) -> Option<f32> {
        v.iter().find(|s| s.key == "stage").and_then(|s| match s.value {
            ParamValue::Float(f) => Some(f),
            _ => None,
        })
    }

    #[test]
    fn idle_when_vrchat_absent() {
        let mut d = Driver::new(Mapping::default());
        assert!(d.tick(T0, &data_pregnant()).is_empty());
    }

    #[test]
    fn first_tick_snaps_and_beats() {
        let mut d = Driver::new(Mapping::default());
        d.set_connected(true);
        let out = d.tick(T0 + 140 * DAY_MS, &data_pregnant());
        let n = names(&out);
        assert!(n.contains(&"appActive") && n.contains(&"appHeartbeat"));
        assert!((stage_of(&out).unwrap() - 0.5).abs() < 1e-4);
    }

    #[test]
    fn stage_resent_every_second() {
        let mut d = Driver::new(Mapping::default());
        d.set_connected(true);
        let data = data_pregnant();
        d.tick(T0, &data);
        // Not on every tick...
        assert!(stage_of(&d.tick(T0 + 200, &data)).is_none());
        // ...but every second, so an in-game change is put back.
        assert!(stage_of(&d.tick(T0 + REFRESH_MS, &data)).is_some());
    }

    #[test]
    fn paused_lets_go_of_the_belly() {
        let mut d = Driver::new(Mapping::default());
        d.set_connected(true);
        let mut data = data_pregnant();
        assert!(stage_of(&d.tick(T0, &data)).is_some());
        data.pregnancies[0].timeline.pause(T0 + 100);
        let extra = |out: &[Send]| out.iter().any(|s| s.key == "bellyExtra");
        for i in 1..20 {
            let out = d.tick(T0 + i * 1000, &data);
            assert!(stage_of(&out).is_none() && !extra(&out), "hands off while paused");
        }
        d.on_param("Pregnancy/Stage", 1.0, true, false);
        assert!(stage_of(&d.tick(T0 + 25_000, &data)).is_none(), "in-game value kept");
        data.pregnancies[0].timeline.resume(T0 + 30_000);
        let out = d.tick(T0 + 30_000, &data);
        assert!(stage_of(&out).is_some() && extra(&out), "sent again on resume");
    }

    #[test]
    fn switching_to_an_avatar_without_a_pregnancy_leaves_its_belly_alone() {
        let mut d = Driver::new(Mapping::default());
        let mut data = AppData::new();
        data.settings.sync_scope = SyncScope::PerAvatar;
        crate::actions::start_pregnancy(&mut data, crate::actions::NewPregnancy { avatar_id: Some("avtr_a".into()), ..Default::default() }, T0);
        d.on_avatar_change("avtr_a", T0);
        assert!(stage_of(&d.tick(T0 + SYNC_SETTLE_MS, &data)).is_some(), "A gets its belly");
        d.on_avatar_change("avtr_b", T0 + 20_000);
        for i in 0..40 {
            assert!(stage_of(&d.tick(T0 + 20_000 + SYNC_SETTLE_MS + i * 500, &data)).is_none(), "B is never flattened");
        }
    }

    #[test]
    fn heartbeat_flips() {
        let mut d = Driver::new(Mapping::default());
        d.set_connected(true);
        let data = AppData::new();
        let beat = |out: Vec<Send>| out.into_iter().find(|s| s.key == "appHeartbeat").map(|s| s.value);
        let a = beat(d.tick(T0, &data)).unwrap();
        assert!(beat(d.tick(T0 + 200, &data)).is_none(), "not before the interval");
        let b = beat(d.tick(T0 + 1000, &data)).unwrap();
        assert_ne!(a, b);
    }

    #[test]
    fn drift_from_avatar_clock_snaps_back() {
        let mut d = Driver::new(Mapping::default());
        d.set_connected(true);
        let data = data_pregnant();
        let now = T0 + 100 * DAY_MS;
        let s = stage_of(&d.tick(now, &data)).unwrap();
        assert!(stage_of(&d.tick(now + 200, &data)).is_none());
        d.on_param("Pregnancy/Stage", s + 0.01, true, false);
        assert!(stage_of(&d.tick(now + 400, &data)).is_some(), "snapped back right away");
    }

    #[test]
    fn extra_size_is_held_like_the_belly() {
        let extra = |out: &[Send]| out.iter().find(|s| s.key == "bellyExtra").map(|s| s.value);
        let mut d = Driver::new(Mapping::default());
        d.set_connected(true);
        let mut data = data_pregnant();
        data.pregnancies[0].baby_count = 2;
        let now = T0 + 100 * DAY_MS;
        assert_eq!(extra(&d.tick(now, &data)), Some(ParamValue::Float(0.35)));
        assert_eq!(extra(&d.tick(now + 200, &data)), None);
        // Changed in-game: put back right away.
        d.on_param("Pregnancy/BellyExtra", 0.0, true, false);
        assert_eq!(extra(&d.tick(now + 400, &data)), Some(ParamValue::Float(0.35)));
        // And every second, in case the change was never reported.
        assert_eq!(extra(&d.tick(now + 400 + REFRESH_MS, &data)), Some(ParamValue::Float(0.35)));
    }

    #[test]
    fn not_pregnant_leaves_belly_alone() {
        let mut d = Driver::new(Mapping::default());
        d.set_connected(true);
        assert!(stage_of(&d.tick(T0, &AppData::new())).is_none());
    }

    #[test]
    fn ending_pregnancy_flattens_once() {
        let mut d = Driver::new(Mapping::default());
        d.set_connected(true);
        let mut data = data_pregnant();
        d.tick(T0 + 100 * DAY_MS, &data);
        data.pregnancies[0].ended_ms = Some(T0);
        assert_eq!(stage_of(&d.tick(T0 + 100 * DAY_MS + 1, &data)), Some(0.0));
        assert!(stage_of(&d.tick(T0 + 100 * DAY_MS + 2, &data)).is_none());
    }

    #[test]
    fn avatar_change_resends_profile_and_snaps() {
        let mut d = Driver::new(Mapping::default());
        d.set_connected(true);
        let data = data_pregnant();
        d.tick(T0, &data);
        d.on_avatar_change("avtr_2", T0);
        // Still loading: nothing yet, not even the heartbeat (only Hide Belly, so its old belly isn't seen).
        assert_eq!(names(&d.tick(T0 + 10, &data)), vec!["sync:Pregnancy/HideBelly"]);
        assert!(stage_of(&d.tick(T0 + SYNC_SETTLE_MS, &data)).is_some());
        // Sent once more a little later, in case it was still loading.
        assert!(stage_of(&d.tick(T0 + SYNC_SETTLE_MS + 10, &data)).is_none());
        assert!(stage_of(&d.tick(T0 + RESEND_AFTER_MS, &data)).is_some());
    }

    #[test]
    fn birth_flattens_everything_even_after_a_resync() {
        let mut d = Driver::new(Mapping::default());
        d.set_connected(true);
        let mut data = data_pregnant();
        data.pregnancies[0].baby_count = 2;
        let t = T0 + 280 * DAY_MS;
        assert!(stage_of(&d.tick(t, &data)).unwrap() > 0.9);
        // The baby is born: the pregnancy ends, and the app resyncs.
        data.pregnancies.clear();
        d.resync();
        let out = d.tick(t + 10, &data);
        assert_eq!(stage_of(&out), Some(0.0));
        assert_eq!(out.iter().find(|s| s.key == "bellyExtra").map(|s| s.value), Some(ParamValue::Float(0.0)));
        // Then the belly is left alone (the in-game menu works again).
        assert_eq!(stage_of(&d.tick(t + 100_000, &data)), None);
    }

    #[test]
    fn avatar_parameters_showing_up_sends_again() {
        let mut d = Driver::new(Mapping::default());
        let data = data_pregnant();
        d.on_avatar_change("avtr_2", T0 - SYNC_SETTLE_MS);
        assert!(stage_of(&d.tick(T0, &data)).is_some());
        assert!(stage_of(&d.tick(T0 + 10, &data)).is_none());
        d.set_avatar_params(vec![("Pregnancy/Stage".into(), Some(0.0))], 0);
        assert!(stage_of(&d.tick(T0 + 20, &data)).is_some());
    }

    #[test]
    fn per_avatar_scope_uses_profile() {
        let mut d = Driver::new(Mapping::default());
        let mut data = data_pregnant();
        data.settings.sync_scope = SyncScope::PerAvatar;
        d.on_avatar_change("avtr_x", T0 - SYNC_SETTLE_MS);
        // No pregnancy linked to this avatar: belly left alone.
        assert!(stage_of(&d.tick(T0, &data)).is_none());
        data.set_current(Some("avtr_x"), Some("p".into()));
        d.resync();
        assert!(stage_of(&d.tick(T0 + 1, &data)).is_some());
    }

    #[test]
    fn optional_params_skipped_when_avatar_lacks_them() {
        let mut d = Driver::new(Mapping::default());
        d.on_avatar_change("avtr_1", T0 - SYNC_SETTLE_MS);
        d.set_avatar_params(vec![("Pregnancy/Stage".into(), Some(0.0))], 0);
        let out = d.tick(T0, &data_pregnant());
        let n = names(&out);
        assert!(n.contains(&"stage"));
        assert!(!n.contains(&"babyCount") && !n.contains(&"waiting") && !n.contains(&"appActive"));
    }

    #[test]
    fn a_parameter_is_only_known_once_the_list_is_read() {
        let mut d = Driver::new(Mapping::default());
        d.on_avatar_change("avtr_1", 0);
        assert!(d.has_param("labor") && !d.knows_param("labor"), "list not read yet");
        d.set_avatar_params(vec![("Pregnancy/Stage".into(), Some(0.0))], 0);
        assert!(!d.has_param("labor") && !d.knows_param("labor"));
        d.on_avatar_change("avtr_2", 10_000);
        d.set_avatar_params(vec![("Pregnancy/Labor".into(), Some(0.0))], 20_000);
        assert!(d.knows_param("labor"));
    }

    #[test]
    fn aliases_are_used() {
        let mut d = Driver::new(Mapping::default());
        d.on_avatar_change("avtr_1", T0 - SYNC_SETTLE_MS);
        d.set_avatar_params(vec![("PregSys_Pregnancy_Stage".into(), Some(0.0))], 0);
        let out = d.tick(T0, &data_pregnant());
        assert_eq!(out.iter().find(|s| s.key == "stage").unwrap().name, "PregSys_Pregnancy_Stage");
    }

    #[test]
    fn twins_and_overdue_make_the_belly_bigger() {
        let extra = |out: &[Send]| out.iter().find(|s| s.key == "bellyExtra").map(|s| s.value);
        let mut d = Driver::new(Mapping::default());
        d.set_connected(true);
        let mut data = data_pregnant();
        assert_eq!(extra(&d.tick(T0 + 140 * DAY_MS, &data)), Some(ParamValue::Float(0.0)));
        data.pregnancies[0].baby_count = 2;
        assert_eq!(extra(&d.tick(T0 + 141 * DAY_MS, &data)), Some(ParamValue::Float(0.35)));
        // Long past the due date: full extra size.
        assert_eq!(extra(&d.tick(T0 + 400 * DAY_MS, &data)), Some(ParamValue::Float(1.0)));
        data.settings.bigger_for_multiples = false;
        data.settings.grow_when_overdue = false;
        assert_eq!(extra(&d.tick(T0 + 401 * DAY_MS, &data)), Some(ParamValue::Float(0.0)));
    }

    #[test]
    fn a_public_instance_hides_the_belly_without_touching_your_choice() {
        let hide = |out: &[Send]| out.iter().find(|s| s.name == "Pregnancy/HideBelly").map(|s| s.value);
        for saved in [None, Some(0.0), Some(1.0)] {
            let mut d = Driver::new(Mapping::default());
            d.set_connected(true);
            let mut data = AppData::new();
            if let Some(v) = saved {
                data.sync_values.insert("Pregnancy/HideBelly".into(), v);
            }
            d.tick(T0, &data);
            d.set_auto_hide(true);
            assert_eq!(hide(&d.tick(T0 + 100, &data)), Some(ParamValue::Bool(true)), "hidden right away ({saved:?})");
            assert_eq!(hide(&d.tick(T0 + 1_000, &data)), None, "once");
            // Its echo, or a toggle in-game, isn't remembered.
            assert_eq!(d.on_sync_param("Pregnancy/HideBelly", 1.0, T0 + 1_100), SyncReport::Safety(true));
            assert_eq!(d.on_sync_param("Pregnancy/HideBelly", 0.0, T0 + 1_200), SyncReport::Safety(false));
            assert!(d.take_sync_saves(T0 + 60_000, SYNC_HOLD_MS).is_empty());
            // Back to a private instance: your own choice comes back.
            d.set_auto_hide(false);
            let back = saved.map_or(false, |v| v > 0.5);
            assert_eq!(hide(&d.tick(T0 + 61_000, &data)), Some(ParamValue::Bool(back)), "{saved:?}");
            assert_eq!(d.on_sync_param("Pregnancy/HideBelly", 0.0, T0 + 62_000), SyncReport::Held);
        }
    }

    #[test]
    fn a_public_instance_keeps_the_belly_hidden_while_switching() {
        let hide = |out: &[Send]| out.iter().find(|s| s.name == "Pregnancy/HideBelly").map(|s| s.value);
        let mut d = Driver::new(Mapping::default());
        let data = AppData::new();
        d.set_auto_hide(true);
        d.on_avatar_change("avtr_new", T0);
        assert_eq!(hide(&d.tick(T0 + 10, &data)), Some(ParamValue::Bool(true)), "while it loads");
        assert_eq!(hide(&d.tick(T0 + 600, &data)), Some(ParamValue::Bool(true)), "again and again");
        assert_eq!(hide(&d.tick(T0 + SYNC_SETTLE_MS + 10, &data)), Some(ParamValue::Bool(true)));
    }

    #[test]
    fn sync_values_follow_you_after_the_avatar_loads() {
        let mut d = Driver::new(Mapping::default());
        let mut data = AppData::new();
        data.sync_values.insert("Pregnancy/HideBelly".into(), 1.0);
        let now = crate::now_ms();
        d.on_avatar_change("avtr_new", now);
        // The new avatar reports its own default: ignored while it loads.
        assert_eq!(d.on_sync_param("Pregnancy/HideBelly", 0.0, now), SyncReport::Ignored);
        let sync = |out: &[Send]| out.iter().find(|s| s.name == "Pregnancy/HideBelly").map(|s| s.value);
        assert_eq!(sync(&d.tick(now, &data)), Some(ParamValue::Bool(true)), "hidden: sent right away");
        assert_eq!(sync(&d.tick(now + SYNC_SETTLE_MS, &data)), Some(ParamValue::Bool(true)));
        assert_eq!(sync(&d.tick(now + SYNC_SETTLE_MS + 10, &data)), None, "sent once");
        // Still loading at 6 s: its default isn't your choice.
        assert_eq!(d.on_sync_param("Pregnancy/HideBelly", 0.0, now + 6_000), SyncReport::Ignored);
        // Loads at 6.5 s; its defaults may still come right after.
        assert!(d.set_avatar_params(vec![("Pregnancy/HideBelly".into(), Some(0.0))], now + 6_500));
        assert_eq!(d.on_sync_param("Pregnancy/HideBelly", 0.0, now + 7_000), SyncReport::Ignored);
        // Changes once it has loaded are held a moment, then remembered.
        let after = now + 6_500 + SYNC_IGNORE_AFTER_LOAD_MS;
        assert_eq!(d.on_sync_param("Pregnancy/HideBelly", 0.0, after), SyncReport::Held);
        assert!(d.take_sync_saves(after + 100, SYNC_HOLD_MS).is_empty(), "held");
        assert_eq!(d.take_sync_saves(after + SYNC_HOLD_MS, SYNC_HOLD_MS), vec![("Pregnancy/HideBelly".to_string(), 0.0)]);
        assert_eq!(d.on_sync_param("Not/Synced", 1.0, after), SyncReport::NotSync);
    }

    fn hide_of(out: &[Send]) -> Option<ParamValue> {
        out.iter().find(|s| s.name == "Pregnancy/HideBelly").map(|s| s.value)
    }

    #[test]
    fn a_hidden_belly_stays_hidden_while_switching() {
        let mut data = AppData::new();
        data.sync_values.insert("Pregnancy/HideBelly".into(), 1.0);
        let mut d = Driver::new(Mapping::default());
        d.on_avatar_change("avtr_a", 0);
        d.set_avatar_params(vec![("Pregnancy/HideBelly".into(), Some(1.0))], 2_000);
        for t in (0..15_000).step_by(100) {
            d.tick(t, &data);
        }
        assert_eq!(hide_of(&d.tick(20_000, &data)), None, "settled: not repeated");
        // The log says you're switching: sent right away, not 3 s after the change.
        d.on_switch_start(30_000, 30_000);
        assert_eq!(hide_of(&d.tick(30_000, &data)), Some(ParamValue::Bool(true)));
        assert_eq!(hide_of(&d.tick(30_200, &data)), None, "every half second");
        assert_eq!(hide_of(&d.tick(30_500, &data)), Some(ParamValue::Bool(true)));
        // Still repeated in the 3 s after the change, while nothing else is sent.
        d.on_avatar_change("avtr_b", 31_000);
        let out = d.tick(31_000, &data);
        assert_eq!(hide_of(&out), Some(ParamValue::Bool(true)));
        assert_eq!(stage_of(&out), None);
        // Loaded at 40 s: repeated until 1.5 s after, then stops.
        d.set_avatar_params(vec![("Pregnancy/HideBelly".into(), Some(0.0))], 40_000);
        assert_eq!(hide_of(&d.tick(41_400, &data)), Some(ParamValue::Bool(true)));
        for t in (41_500..60_000).step_by(100) {
            d.tick(t, &data);
        }
        assert_eq!(hide_of(&d.tick(60_000, &data)), None);
    }

    #[test]
    fn a_shown_belly_is_hidden_while_switching_until_its_size_is_sent() {
        let mut data = data_pregnant();
        data.sync_values.insert("Pregnancy/HideBelly".into(), 0.0);
        let mut d = Driver::new(Mapping::default());
        d.on_avatar_change("avtr_a", T0);
        d.set_avatar_params(vec![("Pregnancy/Stage".into(), Some(0.0)), ("Pregnancy/HideBelly".into(), Some(0.0))], T0 + 2_000);
        for t in (T0..T0 + 15_000).step_by(100) {
            d.tick(t, &data);
        }
        assert!(!d.load_hidden());
        // The log says you're switching: hidden right away.
        d.on_switch_start(T0 + 30_000, T0 + 30_000);
        assert_eq!(hide_of(&d.tick(T0 + 30_000, &data)), Some(ParamValue::Bool(true)));
        // VRChat reports B's own saved values just before the change: not yours.
        assert_eq!(d.on_sync_param("Pregnancy/HideBelly", 0.0, T0 + 30_900), SyncReport::Ignored);
        d.on_avatar_change("avtr_b", T0 + 31_000);
        let list = vec![("Pregnancy/Stage".into(), Some(0.2)), ("Pregnancy/HideBelly".into(), Some(0.0))];
        let mut stage_at = None;
        let mut shown_at = None;
        for t in (T0 + 31_000..T0 + 60_000).step_by(100) {
            if t == T0 + 40_000 {
                assert!(d.set_avatar_params(list.clone(), t), "B has loaded");
            }
            let out = d.tick(t, &data);
            if stage_of(&out).is_some() && t >= T0 + 40_000 {
                stage_at.get_or_insert(t);
            }
            match hide_of(&out) {
                Some(ParamValue::Bool(false)) => {
                    assert!(shown_at.is_none(), "shown once");
                    let i = out.iter().position(|s| s.name == "Pregnancy/HideBelly").unwrap();
                    assert!(stage_at.is_some() || out[..i].iter().any(|s| s.key == "stage"), "its size goes first");
                    shown_at = Some(t);
                }
                Some(_) => assert!(shown_at.is_none() && t < T0 + 41_500, "hidden only while it loads ({t})"),
                None => {}
            }
            if t < T0 + 41_500 {
                assert!(d.load_hidden(), "still hidden at {t}");
            }
        }
        assert_eq!(shown_at, Some(T0 + 41_500), "shown 1.5 s after loading");
        assert!(stage_at.is_some_and(|t| t < T0 + 41_500), "its size was sent first");
        // Your choice stays: the app's hide was never remembered.
        assert!(d.take_sync_saves(T0 + 60_000, SYNC_HOLD_MS).is_empty());
    }

    #[test]
    fn an_avatar_without_a_pregnancy_isnt_hidden_while_switching() {
        let mut d = Driver::new(Mapping::default());
        let data = AppData::new();
        d.on_avatar_change("avtr_a", 0);
        for t in (0..5_000).step_by(100) {
            assert!(hide_of(&d.tick(t, &data)).is_none(), "its belly is its own ({t})");
        }
    }

    #[test]
    fn loading_ends_by_the_cap_without_a_new_list() {
        let mut d = Driver::new(Mapping::default());
        let data = AppData::new();
        d.on_avatar_change("avtr_a", 0);
        d.set_avatar_params(vec![("Pregnancy/Stage".into(), Some(0.0))], 2_000);
        assert!(!d.loading());
        // The log says you're switching, but no avatar change or new list ever comes.
        d.on_switch_start(10_000, 10_000);
        d.tick(20_000, &data);
        assert!(d.loading(), "still waiting");
        d.tick(10_000 + LOAD_CAP_MS, &data);
        assert!(!d.loading() && !d.sync_ignored(10_000 + LOAD_CAP_MS), "given up at the cap");
    }

    #[test]
    fn a_shown_belly_isnt_sent_early() {
        let mut data = AppData::new();
        data.sync_values.insert("Pregnancy/HideBelly".into(), 0.0);
        let mut d = Driver::new(Mapping::default());
        d.on_avatar_change("avtr_a", 0);
        d.on_switch_start(1_000, 1_000);
        assert_eq!(hide_of(&d.tick(1_000, &data)), None);
        assert_eq!(hide_of(&d.tick(SYNC_SETTLE_MS, &data)), Some(ParamValue::Bool(false)), "the usual send");
    }

    #[test]
    fn values_reported_just_before_a_switch_are_the_next_avatars() {
        let mut d = Driver::new(Mapping::default());
        d.on_avatar_change("avtr_a", 0);
        d.set_avatar_params(vec![("Pregnancy/HideBelly".into(), Some(0.0))], 2_000);
        // You unhide on A: remembered.
        assert_eq!(d.on_sync_param("Pregnancy/HideBelly", 0.0, 10_000), SyncReport::Held);
        assert_eq!(d.take_sync_saves(12_000, SYNC_HOLD_MS), vec![("Pregnancy/HideBelly".to_string(), 0.0)]);
        // Switching to B: VRChat reports B's own value, then says the avatar changed.
        assert_eq!(d.on_sync_param("Pregnancy/HideBelly", 1.0, 20_000), SyncReport::Held);
        d.on_avatar_change("avtr_b", 20_300);
        assert!(d.take_sync_saves(30_000, SYNC_HOLD_MS).is_empty(), "B's value never replaces your choice");
        assert_eq!(d.take_sync_dropped(), vec!["Pregnancy/HideBelly".to_string()]);
    }

    #[test]
    fn a_switch_in_the_log_guards_however_long_loading_takes() {
        let mut d = Driver::new(Mapping::default());
        d.on_avatar_change("avtr_a", 0);
        d.set_avatar_params(vec![("Pregnancy/HideBelly".into(), Some(0.0))], 2_000);
        // You unhide at 10 s, then switch at 11 s (read from the log at 11.8 s).
        assert_eq!(d.on_sync_param("Pregnancy/HideBelly", 0.0, 10_000), SyncReport::Held);
        d.on_switch_start(11_000, 11_800);
        assert_eq!(d.take_sync_saves(11_800, SYNC_HOLD_MS), vec![("Pregnancy/HideBelly".to_string(), 0.0)], "yours: saved right away");
        // B takes 40 s to download, then reports its own value well before the change.
        assert_eq!(d.on_sync_param("Pregnancy/HideBelly", 1.0, 25_000), SyncReport::Ignored);
        d.on_avatar_change("avtr_b", 51_000);
        assert_eq!(d.on_sync_param("Pregnancy/HideBelly", 1.0, 51_000), SyncReport::Ignored);
        assert!(d.take_sync_saves(60_000, SYNC_HOLD_MS).is_empty());
    }

    #[test]
    fn a_fast_switch_read_late_from_the_log() {
        let mut d = Driver::new(Mapping::default());
        d.on_avatar_change("avtr_a", 0);
        d.set_avatar_params(vec![("Pregnancy/HideBelly".into(), Some(0.0))], 2_000);
        // Cached avatar: switch logged at 16 s, B's value at 16.5 s, change at 16.5 s, log read at 17 s.
        assert_eq!(d.on_sync_param("Pregnancy/HideBelly", 1.0, 16_500), SyncReport::Held);
        d.on_avatar_change("avtr_b", 16_500);
        d.on_switch_start(16_000, 17_000);
        assert!(!d.loading() || d.sync_ignored(17_000), "the late log line changes nothing");
        assert!(d.take_sync_saves(20_000, SYNC_HOLD_MS).is_empty());
    }

    #[test]
    fn the_old_avatars_list_doesnt_count_as_loaded() {
        let mut d = Driver::new(Mapping::default());
        let list = || vec![("Pregnancy/HideBelly".to_string(), Some(0.0))];
        d.on_avatar_change("avtr_a", 0);
        assert!(d.set_avatar_params(list(), 4_000));
        d.on_avatar_change("avtr_b", 20_000);
        assert!(!d.set_avatar_params(list(), 21_500), "same list right away: still the old avatar");
        assert!(d.loading() && d.sync_ignored(30_000));
        assert!(d.set_avatar_params(list(), 26_000), "same list later: an avatar with the same parameters");
        assert!(!d.sync_ignored(26_000 + SYNC_IGNORE_AFTER_LOAD_MS));
    }

    #[test]
    fn never_listed_stops_ignoring_after_a_while() {
        let mut d = Driver::new(Mapping::default());
        d.on_avatar_change("avtr_a", 0);
        assert!(d.sync_ignored(LOAD_CAP_MS - 1));
        assert!(!d.sync_ignored(LOAD_CAP_MS));
    }

    #[test]
    fn slow_avatar_loads_keep_your_sync_values() {
        let mut d = Driver::new(Mapping::default());
        let mut data = AppData::new();
        data.sync_values.insert("Pregnancy/HideBelly".into(), 1.0);
        let now = crate::now_ms();
        d.on_avatar_change("avtr_big", now);
        d.tick(now + SYNC_SETTLE_MS, &data);
        // Loads at 15 s and reports its defaults right after.
        d.set_avatar_params(vec![("Pregnancy/HideBelly".into(), Some(0.0))], now + 15_000);
        assert_eq!(d.on_sync_param("Pregnancy/HideBelly", 0.0, now + 16_000), SyncReport::Ignored);
        let sync = |out: &[Send]| out.iter().find(|s| s.name == "Pregnancy/HideBelly").map(|s| s.value);
        assert_eq!(sync(&d.tick(now + 15_200, &data)), Some(ParamValue::Bool(true)), "sent when it loads");
        assert_eq!(sync(&d.tick(now + 17_000, &data)), Some(ParamValue::Bool(true)), "and once more after"); 
    }

    #[test]
    fn per_avatar_names_win() {
        let mut d = Driver::new(Mapping::default());
        let mut data = data_pregnant();
        crate::actions::touch_avatar(&mut data, "avtr_x", 0);
        data.avatars.get_mut("avtr_x").unwrap().param_names.insert("stage".into(), "Belly/Size".into());
        d.on_avatar_change("avtr_x", T0 - SYNC_SETTLE_MS);
        let out = d.tick(T0, &data);
        assert_eq!(out.iter().find(|s| s.key == "stage").unwrap().name, "Belly/Size");
    }

    #[test]
    fn baby_count_is_sent_from_the_start() {
        let mut d = Driver::new(Mapping::default());
        d.set_connected(true);
        let mut data = data_pregnant();
        data.pregnancies[0].baby_count = 2;
        let n = |out: &[Send]| out.iter().find(|s| s.key == "babyCount").map(|s| s.value);
        assert_eq!(n(&d.tick(T0 + 7 * crate::timeline::DAY_MS, &data)), Some(ParamValue::Int(2)), "before the reveal too");
        data.pregnancies.clear();
        assert_eq!(n(&d.tick(T0 + 8 * crate::timeline::DAY_MS, &data)), Some(ParamValue::Int(0)), "0 when not pregnant");
    }

    #[test]
    fn kicks_start_at_week_16_and_reset_to_zero() {
        let mut d = Driver::new(Mapping::default());
        d.set_connected(true);
        let data = data_pregnant(); // realtime: week = days / 7
        let kick = |out: &[Send]| out.iter().find(|s| s.key == "fetalMovement").map(|s| s.value);
        // Week 10: never kicks.
        for i in 0..50 {
            assert_eq!(kick(&d.tick(T0 + 70 * DAY_MS + i * 60_000, &data)), None);
        }
        // Week 30: within an hour a kick comes, then goes back to 0.
        let start = T0 + 210 * DAY_MS;
        let mut sent = None;
        for i in 0..120 {
            if let Some(v) = kick(&d.tick(start + i * 30_000, &data)) {
                sent = Some((i, v));
                break;
            }
        }
        let (i, v) = sent.expect("a kick within an hour");
        assert_ne!(v, ParamValue::Int(0));
        assert_eq!(d.take_kicks().len(), 1);
        let back = (1..10).find_map(|j| kick(&d.tick(start + i * 30_000 + j * 1000, &data)));
        assert_eq!(back, Some(ParamValue::Int(0)));
    }

    #[test]
    fn kicks_off_means_none() {
        let mut d = Driver::new(Mapping::default());
        d.set_connected(true);
        let mut data = data_pregnant();
        data.settings.kicks = false;
        let start = T0 + 210 * DAY_MS;
        assert!((0..200).all(|i| d.tick(start + i * 60_000, &data).iter().all(|s| s.key != "fetalMovement")));
    }

    #[test]
    fn changing_how_often_or_the_personality_restarts_the_wait() {
        let mut d = Driver::new(Mapping::default());
        d.set_connected(true);
        let mut data = data_pregnant();
        data.settings.kicks_with_partner = false;
        data.settings.kick_frequency = movement::KickFrequency::Calm;
        data.pregnancies[0].kick_mood = Some(movement::KickMood::Sleepy);
        let start = T0 + 210 * DAY_MS;
        let kicked = |d: &mut Driver, data: &AppData, from: i64, secs: i64| (0..secs).any(|i| d.tick(from + i * 1000, data).iter().any(|s| s.key == "fetalMovement" && s.value != ParamValue::Int(0)));
        // Sleepy and calm: 16 minutes at the very least.
        assert!(!kicked(&mut d, &data, start, 60));
        data.settings.kick_frequency = movement::KickFrequency::Active;
        data.pregnancies[0].kick_mood = Some(movement::KickMood::Bouncy);
        // Bouncy and active: 4 minutes at the very most, even in a quiet spell.
        assert!(kicked(&mut d, &data, start + 60_000, 241));
    }

    #[test]
    fn hidden_belly_never_kicks() {
        let mut d = Driver::new(Mapping::default());
        d.set_connected(true);
        let mut data = data_pregnant();
        let start = T0 + 210 * DAY_MS;
        let hide = d.mapping().sync_role(SyncRole::HideBelly).unwrap().name.clone();
        data.sync_values.insert(hide.clone(), 1.0);
        let kicked = |d: &mut Driver, data: &AppData, from: i64| (0..500).any(|i| d.tick(from + i * 60_000, data).iter().any(|s| s.key == "fetalMovement" && s.value != ParamValue::Int(0)));
        assert!(!kicked(&mut d, &data, start), "Hide Belly on: no kicks");
        d.kick_now(KickStrength::Strong);
        assert!(!kicked(&mut d, &data, start + 500 * 60_000), "not even the debug kick");
        // Shown again: kicks come back.
        data.sync_values.insert(hide, 0.0);
        assert!(kicked(&mut d, &data, start + 1000 * 60_000));
    }

    #[test]
    fn paused_still_kicks() {
        let mut d = Driver::new(Mapping::default());
        d.set_connected(true);
        let mut data = data_pregnant();
        let start = T0 + 210 * DAY_MS;
        data.pregnancies[0].timeline.pause(start);
        let kicked = (0..2000).any(|i| d.tick(start + i * 60_000, &data).iter().any(|s| s.key == "fetalMovement" && s.value != ParamValue::Int(0)));
        assert!(kicked, "kicks carry on while paused");
    }

    #[test]
    fn eggs_kick_like_babies() {
        let mut d = Driver::new(Mapping::default());
        d.set_connected(true);
        let mut data = data_pregnant();
        data.pregnancies[0].kind = crate::model::BodyKind::Egg;
        let start = T0 + 210 * DAY_MS;
        let kicked = (0..2000).any(|i| d.tick(start + i * 60_000, &data).iter().any(|s| s.key == "fetalMovement" && s.value != ParamValue::Int(0)));
        assert!(kicked, "an egg avatar with FetalMovement kicks");
    }

    #[test]
    fn no_kicks_without_fetal_movement() {
        let mut d = Driver::new(Mapping::default());
        d.set_connected(true);
        let mapping = Mapping::default();
        let names = ["stage", "appActive", "appHeartbeat"].map(|k| (mapping.parameters[k].name.clone(), None));
        d.set_avatar_params(names.to_vec(), T0);
        let data = data_pregnant();
        let start = T0 + 210 * DAY_MS;
        assert!((0..2000).all(|i| d.tick(start + i * 60_000, &data).iter().all(|s| s.key != "fetalMovement")));
        assert!(d.take_kicks().is_empty());
    }

    /// A driver for an avatar with the core parameters plus `extra` keys.
    fn kick_avatar(extra: &[&str]) -> Driver {
        let mapping = Mapping::default();
        let mut d = Driver::new(mapping.clone());
        d.set_connected(true);
        let names: Vec<_> = ["stage", "appActive", "appHeartbeat", "labor"]
            .iter()
            .chain(extra)
            .map(|k| (mapping.parameters[*k].name.clone(), None))
            .collect();
        d.set_avatar_params(names, T0);
        d
    }

    #[test]
    fn fetal_movement_gets_1_2_3_then_0() {
        let mut d = kick_avatar(&["fetalMovement"]);
        let data = data_pregnant();
        let start = T0 + 210 * DAY_MS;
        for (i, (s, code)) in [(KickStrength::Weak, 1), (KickStrength::Strong, 2), (KickStrength::Extreme, 3)].into_iter().enumerate() {
            let at = start + i as i64 * 60_000;
            d.kick_now(s);
            let out = d.tick(at, &data);
            assert_eq!(out.iter().find(|s| s.key == "fetalMovement").map(|s| s.value), Some(ParamValue::Int(code)));
            let back = (1..10).find_map(|j| d.tick(at + j * 1000, &data).into_iter().find(|s| s.key == "fetalMovement").map(|s| s.value));
            assert_eq!(back, Some(ParamValue::Int(0)));
        }
        // Its own kicks too: a day of them, all 1-3 then 0.
        let mut seen = vec![];
        for i in 0..2000 {
            seen.extend(d.tick(start + 600_000 + i * 30_000, &data).into_iter().filter(|s| s.key == "fetalMovement").map(|s| s.value));
        }
        assert!(seen.iter().any(|v| *v != ParamValue::Int(0)), "it kicks");
        assert!(seen.iter().all(|v| matches!(v, ParamValue::Int(0..=3))));
    }

    #[test]
    fn contractions_are_4_for_30_s_then_0() {
        let mut d = kick_avatar(&["fetalMovement"]);
        let mut data = data_pregnant();
        let start = T0 + 280 * DAY_MS;
        data.pregnancies[0].labor = Some(crate::labor::Labor::new(false, 20, start));
        let mut seen = vec![];
        for i in 0..=400 {
            for s in d.tick(start + i * 1000, &data) {
                if s.key == "fetalMovement" {
                    seen.push((i, s.value));
                }
            }
        }
        assert_eq!(seen, vec![(300, ParamValue::Int(4)), (330, ParamValue::Int(0))]);
    }

    #[test]
    fn an_avatar_without_fetal_movement_gets_no_kicks() {
        let mut d = kick_avatar(&[]);
        let data = data_pregnant();
        let start = T0 + 210 * DAY_MS;
        d.kick_now(KickStrength::Strong);
        assert!((0..2000).all(|i| d.tick(start + i * 60_000, &data).iter().all(|s| s.key != "fetalMovement")));
        assert!(d.take_kicks().is_empty());
    }

    #[test]
    fn a_per_avatar_fetal_movement_name_is_used() {
        let mut d = Driver::new(Mapping::default());
        d.set_connected(true);
        let mut data = data_pregnant();
        crate::actions::touch_avatar(&mut data, "avtr_x", 0);
        data.avatars.get_mut("avtr_x").unwrap().param_names.insert("fetalMovement".into(), "Mine/Kick".into());
        d.on_avatar_change("avtr_x", T0 - SYNC_SETTLE_MS);
        d.kick_now(KickStrength::Strong);
        let out = d.tick(T0 + 210 * DAY_MS, &data);
        let k = out.iter().find(|s| s.key == "fetalMovement").expect("kicked");
        assert_eq!((k.name.as_str(), k.value), ("Mine/Kick", ParamValue::Int(2)));
    }

    #[test]
    fn debug_kick_is_sent_right_away() {
        let mut d = Driver::new(Mapping::default());
        d.set_connected(true);
        d.kick_now(KickStrength::Extreme);
        let out = d.tick(T0, &AppData::new());
        assert_eq!(out.iter().find(|s| s.key == "fetalMovement").map(|s| s.value), Some(ParamValue::Int(3)));
    }

    #[test]
    fn grace_period_holds_belly_flat() {
        let mut d = Driver::new(Mapping::default());
        d.set_connected(true);
        let mut data = AppData::new();
        data.waiting.push(crate::model::PendingConception::default());
        assert_eq!(stage_of(&d.tick(T0, &data)), Some(0.0));
        assert!(stage_of(&d.tick(T0 + 10, &data)).is_none());
        // The avatar's own system bumps the belly: it's snapped back to flat.
        d.on_param("Pregnancy/Stage", 0.01, false, true);
        assert_eq!(stage_of(&d.tick(T0 + 20, &data)), Some(0.0));
    }

    #[test]
    fn pulses_go_true_then_false() {
        let mut m = Mapping::default();
        let def = ParamDef { name: "Test/Pulse".into(), kind: ParamType::Bool, synced: false, required: false, optional: true, aliases: vec![] };
        m.parameters.insert("testPulse".into(), def);
        let mut d = Driver::new(m);
        d.set_connected(true);
        let data = AppData::new();
        d.tick(T0, &data);
        d.pulse("testPulse", T0, 1000);
        let v = |out: Vec<Send>| out.into_iter().find(|s| s.key == "testPulse").map(|s| s.value);
        assert_eq!(v(d.tick(T0 + 10, &data)), Some(ParamValue::Bool(true)));
        assert_eq!(v(d.tick(T0 + 500, &data)), None);
        assert_eq!(v(d.tick(T0 + 1100, &data)), Some(ParamValue::Bool(false)));
    }

    #[test]
    fn handoff_sends_final_stage_then_releases() {
        let mut d = Driver::new(Mapping::default());
        d.set_connected(true);
        let out = d.handoff(T0 + 140 * DAY_MS, &data_pregnant());
        assert_eq!(names(&out), vec!["stage", "appActive"]);
        assert_eq!(out[1].value, ParamValue::Bool(false));
    }

    #[test]
    fn labor_sends_its_phase_and_contractions_instead_of_kicks() {
        let mut d = Driver::new(Mapping::default());
        d.set_connected(true);
        let mut data = data_pregnant();
        let start = T0 + 280 * DAY_MS;
        data.pregnancies[0].labor = Some(crate::labor::Labor::new(false, 20, start));
        let val = |out: &[Send], k: &str| out.iter().find(|s| s.key == k).map(|s| s.value);
        assert_eq!(val(&d.tick(start, &data), "labor"), Some(ParamValue::Int(1)));
        // The first contraction 5 minutes in, held for 30 s.
        let mut seen = vec![];
        for i in 1..=400 {
            if let Some(v) = val(&d.tick(start + i * 1000, &data), "fetalMovement") {
                seen.push((i, v));
            }
        }
        assert_eq!(seen, vec![(300, ParamValue::Int(4)), (330, ParamValue::Int(0))]);
        assert!(d.take_kicks().is_empty(), "contractions aren't kicks");
        // Paused labor (another avatar): no contractions.
        data.pregnancies[0].labor.as_mut().unwrap().paused = true;
        assert!((401..1000).all(|i| val(&d.tick(start + i * 1000, &data), "fetalMovement").is_none()));
    }

    #[test]
    fn quiet_early_labor_looks_like_no_labor() {
        let mut d = Driver::new(Mapping::default());
        d.set_connected(true);
        let mut data = data_pregnant();
        data.settings.labor.quiet_early = true;
        let start = T0 + 280 * DAY_MS;
        data.pregnancies[0].labor = Some(crate::labor::Labor::new(false, 20, start));
        let val = |out: &[Send], k: &str| out.iter().find(|s| s.key == k).map(|s| s.value);
        assert_eq!(val(&d.tick(start, &data), "labor"), Some(ParamValue::Int(0)));
        let contraction = (1..=600).any(|i| val(&d.tick(start + i * 1000, &data), "fetalMovement") == Some(ParamValue::Int(4)));
        assert!(!contraction, "no contractions before the water breaks");
        data.pregnancies[0].labor.as_mut().unwrap().phase = crate::labor::Phase::Active;
        assert_eq!(val(&d.tick(start + 700_000, &data), "labor"), Some(ParamValue::Int(2)));
    }

    #[test]
    fn after_a_birth_the_belly_goes_down_slowly() {
        let mut d = Driver::new(Mapping::default());
        d.set_connected(true);
        let mut data = data_pregnant();
        let t = T0 + 280 * DAY_MS;
        assert_eq!(stage_of(&d.tick(t, &data)), Some(1.0));
        crate::actions::give_birth(&mut data, "p", t + 100);
        let out = d.tick(t + 200, &data);
        assert!(stage_of(&out).unwrap() > 0.9);
        assert_eq!(out.iter().find(|s| s.key == "labor").map(|s| s.value), Some(ParamValue::Int(crate::labor::BORN_VALUE)));
        let half = stage_of(&d.tick(t + 200 + BIRTH_SHRINK_MS / 2, &data)).unwrap();
        assert!((half - 0.5).abs() < 0.05, "{half}");
        let out = d.tick(t + 200 + BIRTH_SHRINK_MS, &data);
        assert_eq!(stage_of(&out), Some(0.0));
        assert_eq!(out.iter().find(|s| s.key == "labor").map(|s| s.value), Some(ParamValue::Int(0)));
        assert_eq!(stage_of(&d.tick(t + 100_000, &data)), None, "then left alone");
    }

    #[test]
    fn switching_away_mid_birth_doesnt_shrink_the_next_avatar() {
        let mut d = Driver::new(Mapping::default());
        let mut data = AppData::new();
        data.settings.sync_scope = SyncScope::PerAvatar;
        let a = crate::actions::start_pregnancy(&mut data, crate::actions::NewPregnancy { avatar_id: Some("avtr_a".into()), ..Default::default() }, T0);
        crate::actions::start_pregnancy(&mut data, crate::actions::NewPregnancy { avatar_id: Some("avtr_b".into()), ..Default::default() }, T0);
        let t = T0 + 200 * DAY_MS;
        d.on_avatar_change("avtr_a", t);
        d.tick(t + SYNC_SETTLE_MS, &data);
        crate::actions::give_birth(&mut data, &a, t + 5_000);
        d.tick(t + 5_100, &data);
        d.on_avatar_change("avtr_b", t + 6_000);
        let out = d.tick(t + 6_000 + SYNC_SETTLE_MS, &data);
        assert!(stage_of(&out).unwrap() > 0.6, "B shows its own pregnancy");
        assert_eq!(out.iter().find(|s| s.key == "labor").map(|s| s.value), Some(ParamValue::Int(0)), "no birth on B");
    }

    #[test]
    fn a_belly_left_behind_is_flattened_until_the_avatar_has_loaded() {
        let mut d = Driver::new(Mapping::default());
        let data = AppData::new();
        d.on_avatar_change("avtr_a", T0);
        d.flatten_left_belly();
        assert_eq!(stage_of(&d.tick(T0 + SYNC_SETTLE_MS, &data)), Some(0.0), "after the settle");
        assert_eq!(stage_of(&d.tick(T0 + SYNC_SETTLE_MS + 200, &data)), None, "not every tick");
        d.set_avatar_params(vec![("Pregnancy/Stage".into(), Some(0.9))], T0 + 4_000);
        assert_eq!(stage_of(&d.tick(T0 + 4_200, &data)), Some(0.0), "again once loaded");
        assert_eq!(stage_of(&d.tick(T0 + RESEND_AFTER_MS, &data)), Some(0.0), "and at the last full send");
        d.resync();
        assert_eq!(stage_of(&d.tick(T0 + 20_000, &data)), None, "then it's yours to set in-game");
    }
}
