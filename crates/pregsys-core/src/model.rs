//! Saved app data. Mirrored in TypeScript at `src/lib/types.ts`.
//!
//! Field names are camelCase on disk so the web UI can use them directly.
//! Every struct uses `#[serde(default)]` so older files load cleanly.

use crate::instance::{InstanceTracker, Person};
use crate::movement::{AllowedKicks, KickFrequency, KickStrength};
use crate::sps::SpsSettings;
use crate::timeline::{DurationMode, Timeline};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const DATA_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum SyncScope {
    /// One pregnancy follows the user onto every avatar.
    #[default]
    Global,
    /// Each avatar has its own pregnancy.
    PerAvatar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum SpoilerMode {
    #[default]
    Surprise,
    Hints,
    All,
}

/// Whether babies get a gender (revealed at week 20).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum GenderMode {
    /// No genders shown.
    Off,
    /// Each baby is randomly a girl or a boy.
    #[default]
    Random,
}

/// How the Movement chart on Home draws kicks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum KickChartStyle {
    /// A smooth line, like a heart rate monitor.
    #[default]
    Line,
    /// One dot per kick, sized by strength.
    Dots,
    /// One bar per stretch of time.
    Bars,
}

/// How likely twins and more are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Multiples {
    /// Twins about 3%, triplets about 0.1%.
    Realistic,
    /// Twins about 10%, triplets about 2%.
    #[default]
    Playful,
    /// Twins 25%, triplets 8%, quads 2%.
    Lots,
}

/// How much a litter's size varies around its usual size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum LitterSpread {
    Little,
    #[default]
    Some,
    Lots,
}

/// Litter mode: litters of about `usual` (1 to `fertility::MAX_BABIES`),
/// varying by `spread`. Used instead of `Multiples` when set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Litter {
    pub usual: u32,
    pub spread: LitterSpread,
}

impl Default for Litter {
    fn default() -> Self {
        Self { usual: 4, spread: LitterSpread::Some }
    }
}

/// How many babies a new pregnancy rolls: a `Multiples` preset or a litter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BabyOdds {
    Preset(Multiples),
    Litter(Litter),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
    /// Dark with true black backgrounds (OLED screens).
    Black,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Theme {
    /// Color set: strawberry, lavender, mint, peach or sky (see src/app.css).
    pub palette: String,
    pub mode: ThemeMode,
    /// Your own accent color, used when `custom_accent` is on.
    pub accent: String,
    pub custom_accent: bool,
    /// Your own background color (None = follows the accent).
    pub background: Option<String>,
}

impl Default for Theme {
    fn default() -> Self {
        Self { palette: "strawberry".into(), mode: ThemeMode::System, accent: "#f59ac0".into(), custom_accent: false, background: None }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct OscSettings {
    pub enabled: bool,
    pub use_oscquery: bool,
    pub send_host: String,
    pub send_port: u16,
    pub recv_port: u16,
}

impl Default for OscSettings {
    fn default() -> Self {
        Self { enabled: true, use_oscquery: true, send_host: "127.0.0.1".into(), send_port: 9000, recv_port: 9001 }
    }
}

/// Where notifications show in your headset. XSOverlay and OVR Toolkit get
/// them while running; SteamVR's own is the fallback, used only when neither
/// of those is on and running.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VrNotices {
    pub xsoverlay: bool,
    pub ovr_toolkit: bool,
    pub steamvr: bool,
}

impl Default for VrNotices {
    fn default() -> Self {
        Self { xsoverlay: true, ovr_toolkit: true, steamvr: false }
    }
}

/// Somewhere a notification can show in your headset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VrTarget {
    Xsoverlay,
    OvrToolkit,
    Steamvr,
}

/// What's running right now, for [`VrNotices::targets`].
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct VrApps {
    pub xsoverlay: bool,
    pub ovr_toolkit: bool,
    pub steamvr: bool,
}

impl VrNotices {
    /// Where a notification goes: every overlay tool that's on and running,
    /// else SteamVR (if on and running), else nowhere.
    pub fn targets(&self, running: VrApps) -> Vec<VrTarget> {
        let mut out = Vec::new();
        if self.xsoverlay && running.xsoverlay {
            out.push(VrTarget::Xsoverlay);
        }
        if self.ovr_toolkit && running.ovr_toolkit {
            out.push(VrTarget::OvrToolkit);
        }
        if out.is_empty() && self.steamvr && running.steamvr {
            out.push(VrTarget::Steamvr);
        }
        out
    }
}

#[cfg(test)]
mod vr_notice_tests {
    use super::*;

    const ALL_ON: VrNotices = VrNotices { xsoverlay: true, ovr_toolkit: true, steamvr: true };

    #[test]
    fn steamvr_is_only_the_fallback() {
        let all = VrApps { xsoverlay: true, ovr_toolkit: true, steamvr: true };
        assert_eq!(ALL_ON.targets(all), vec![VrTarget::Xsoverlay, VrTarget::OvrToolkit]);
        let xso = VrApps { xsoverlay: true, steamvr: true, ..Default::default() };
        assert_eq!(ALL_ON.targets(xso), vec![VrTarget::Xsoverlay]);
        let ovrt = VrApps { ovr_toolkit: true, steamvr: true, ..Default::default() };
        assert_eq!(ALL_ON.targets(ovrt), vec![VrTarget::OvrToolkit]);
        let steamvr = VrApps { steamvr: true, ..Default::default() };
        assert_eq!(ALL_ON.targets(steamvr), vec![VrTarget::Steamvr]);
    }

    #[test]
    fn a_tool_thats_off_doesnt_count_or_block_the_fallback() {
        let s = VrNotices { xsoverlay: false, ..ALL_ON };
        let xso = VrApps { xsoverlay: true, steamvr: true, ..Default::default() };
        assert_eq!(s.targets(xso), vec![VrTarget::Steamvr]);
    }

    #[test]
    fn nothing_on_or_running_goes_nowhere() {
        assert!(VrNotices { xsoverlay: false, ovr_toolkit: false, steamvr: false }.targets(VrApps { xsoverlay: true, ovr_toolkit: true, steamvr: true }).is_empty());
        assert!(ALL_ON.targets(VrApps::default()).is_empty());
        assert!(VrNotices::default().targets(VrApps { steamvr: true, ..Default::default() }).is_empty(), "SteamVR is off by default");
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub sync_scope: SyncScope,
    /// Sync: how long an in-game change waits before it's remembered (a
    /// switch in that time drops it; it's the next avatar's own value).
    pub sync_wait_ms: u32,
    /// The user's own species (used when an avatar profile has none).
    pub user_species: String,
    pub hybrid_chance: f64,
    pub spoiler_mode: SpoilerMode,
    pub theme: Theme,
    pub start_with_steamvr: bool,
    pub start_with_os: bool,
    pub start_in_tray: bool,
    pub exit_with_steamvr: bool,
    /// "Resting holds off labor" reads your posture from SteamVR's tracking
    /// (off: VRChat's Upright and seats only).
    pub vr_posture: bool,
    /// Notifications in your headset (see `VrNotices`).
    pub vr_notices: VrNotices,
    /// SteamVR learns your normal height as you play (off: only the one you
    /// set). For "Resting holds off labor".
    pub vr_height_auto: bool,
    /// Avatars you wear are added to the Avatars list on their own.
    pub auto_add_avatars: bool,
    /// Closing the window keeps the app running in the tray (else it quits).
    pub close_to_tray: bool,
    pub heartbeat_sound: bool,
    pub sound_volume: f64,
    pub reveal_pulse: bool,
    pub kick_events: bool,
    pub notifications: bool,
    pub default_mode: DurationMode,
    pub default_speed: f64,
    /// Length for new pregnancies in custom mode (the last one picked).
    pub default_custom_ms: Option<i64>,
    /// Minutes with no joins/leaves before a lone other player counts as the partner.
    pub settle_minutes: u32,
    /// Belly defaults; avatar profiles can override each one.
    pub hide_belly: bool,
    pub belly_scale: f64,
    pub fetal_sounds: Option<bool>,
    pub osc: OscSettings,
    /// Messages in VRChat's chatbox when things happen.
    pub chatbox: crate::chatbox::ChatboxSettings,
    /// Manually chosen VRChat log folder (None = auto-detect).
    pub log_dir: Option<String>,
    pub read_logs: bool,
    /// Fetch partners' pictures from their public VRChat profile page.
    pub show_pictures: bool,
    /// Privacy mode (UI only): people's names become "Hidden #123" and their
    /// pictures are blurred, for streaming and screenshots.
    pub privacy_mode: bool,
    /// Privacy mode still shows your own name and picture (only others are hidden).
    pub privacy_show_me: bool,
    /// Privacy mode turns on by itself while a streaming or recording app
    /// runs (not saved: it goes off again when the app closes).
    pub privacy_when_recording: bool,
    /// Fertility cycle + grace period: in-game fun doesn't start a pregnancy
    /// right away; the outcome is rolled and revealed later.
    pub fertility: bool,
    /// Chance of pregnancy on the most fertile day.
    pub fertility_peak: f64,
    /// Minutes from a WooHoo until you find out (None = match the pregnancy length).
    pub grace_minutes: Option<u32>,
    /// When the current cycle started (day 1).
    pub cycle_anchor_ms: Option<i64>,
    /// Fertile at set hours every day instead of the cycle (None = the cycle).
    pub fertile_hours: Option<FertileHours>,
    pub multiples: Multiples,
    /// Litter mode (used instead of `multiples` when set). A separate field so
    /// older versions still read the file.
    pub litter: Option<Litter>,
    /// Extra size (bellyExtra): twins and more make the belly bigger.
    pub bigger_for_multiples: bool,
    /// Extra size: the belly keeps growing past the due date.
    pub grow_when_overdue: bool,
    pub gender_mode: GenderMode,
    /// Belly movement: the app sends kicks to the avatar.
    pub kicks: bool,
    pub kick_frequency: KickFrequency,
    pub allowed_kicks: AllowedKicks,
    /// Kicks come more often (and stronger) while the partner is here.
    pub kicks_with_partner: bool,
    /// Each baby has its own personality and busy or quiet spells (off: the
    /// same every time).
    pub kick_moods: bool,
    /// How the Movement chart draws kicks (picked on the chart).
    pub kick_chart: KickChartStyle,
    /// A WooHoo while pregnant (given or received) wakes the baby up for a while.
    pub woohoo_wakes: bool,
    /// When labor starts, how long it takes, and whether it waits for the partner.
    pub labor: crate::labor::LaborSettings,
    /// Feel it: kicks and labor as vibration (toys through OGB, SteamVR controllers).
    pub haptics: crate::haptics::HapticSettings,
    /// Hiding the belly and holding off labor in some instance types (public, ...).
    pub safety: crate::safety::SafetySettings,
    /// Detecting WooHoos from SPS sockets.
    pub sps: SpsSettings,
    /// Old saves only: partners pinned to the top of the Partners tab (their
    /// user ID, else their name in lower case). Turned into your partners on
    /// load (`actions::pins_to_partners`).
    pub pinned_partners: Vec<String>,
    /// Only WooHoos with one of your partners (`AppData::my_partners`) can
    /// start a pregnancy or a wait. Others are kept in the history.
    pub partners_only: bool,
    /// Hidden debug tools (tap the title 5 times).
    pub debug: bool,
    pub onboarded: bool,
    /// When you started using the app (the feedback popup waits a week).
    pub first_used_ms: Option<i64>,
    /// When the feedback popup was last shown (it comes back every 3 months).
    pub feedback_asked_ms: Option<i64>,
    /// "Never ask again" in the feedback popup.
    pub feedback_never: bool,
    /// The app version whose What's new pop-up was shown (it shows once after each update).
    pub seen_version: Option<String>,
    /// Get the next beta (Settings > Updates). Turns itself off when there's no
    /// beta newer than the latest release, so each beta is opt-in.
    pub beta_updates: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            sync_scope: SyncScope::Global,
            sync_wait_ms: crate::driver::SYNC_HOLD_MS as u32,
            user_species: "human".into(),
            hybrid_chance: 0.05,
            spoiler_mode: SpoilerMode::Surprise,
            theme: Theme::default(),
            start_with_steamvr: false,
            start_with_os: false,
            start_in_tray: false,
            exit_with_steamvr: false,
            vr_posture: true,
            vr_notices: VrNotices::default(),
            vr_height_auto: true,
            auto_add_avatars: true,
            close_to_tray: true,
            heartbeat_sound: false,
            sound_volume: 0.5,
            reveal_pulse: true,
            kick_events: true,
            notifications: true,
            default_mode: DurationMode::Custom,
            default_speed: 1.0,
            default_custom_ms: Some(30 * crate::timeline::DAY_MS),
            settle_minutes: 10,
            hide_belly: false,
            belly_scale: 1.0,
            fetal_sounds: None,
            osc: OscSettings::default(),
            chatbox: Default::default(),
            log_dir: None,
            read_logs: true,
            show_pictures: false,
            privacy_mode: false,
            privacy_show_me: false,
            privacy_when_recording: true,
            fertility: true,
            fertility_peak: 0.6,
            grace_minutes: None,
            cycle_anchor_ms: None,
            fertile_hours: None,
            multiples: Multiples::Playful,
            litter: None,
            bigger_for_multiples: true,
            grow_when_overdue: true,
            gender_mode: GenderMode::Random,
            kicks: true,
            kick_frequency: KickFrequency::Normal,
            allowed_kicks: AllowedKicks::default(),
            kicks_with_partner: false,
            kick_moods: true,
            kick_chart: KickChartStyle::default(),
            woohoo_wakes: true,
            labor: Default::default(),
            haptics: Default::default(),
            safety: Default::default(),
            sps: SpsSettings::default(),
            pinned_partners: Vec::new(),
            partners_only: false,
            debug: false,
            onboarded: false,
            first_used_ms: None,
            feedback_asked_ms: None,
            feedback_never: false,
            seen_version: None,
            beta_updates: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum BodyKind {
    #[default]
    Human,
    Furry,
    Egg,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum PartnerStatus {
    /// Exactly one other person was there; not confirmed yet.
    Guessed,
    Confirmed,
    #[default]
    Unknown,
    /// Typed in by hand.
    Manual,
    /// Picked at random from the people in the instance.
    Random,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum SpeciesSource {
    /// Guessed from the avatar name.
    Guess,
    Confirmed,
    /// Unknown partner: use the user's species.
    #[default]
    Fallback,
    Manual,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Partner {
    pub status: PartnerStatus,
    pub name: Option<String>,
    pub user_id: Option<String>,
    pub avatar_name: Option<String>,
    pub species: Option<String>,
    pub species_source: SpeciesSource,
    /// Everyone shared with around conception (for the "who was it?" card).
    pub candidates: Vec<Person>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum BabyMode {
    /// Traits come from the seeded roll.
    #[default]
    Rolled,
    /// Traits were planned by hand; never changed automatically.
    Manual,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SpeciesBlend {
    /// species id -> weight (weights sum to 1). One entry = pure species.
    pub parts: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Baby {
    pub index: u32,
    pub name: Option<String>,
    pub mode: BabyMode,
    /// Manual species override (marked manual, never rerolled).
    pub manual_species: Option<SpeciesBlend>,
    /// Trait key -> value the user locked or set by hand.
    pub locks: BTreeMap<String, String>,
    /// Bumped by "reroll the rest" so unlocked traits get a new seed.
    pub reroll: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct OscHints {
    /// Species index for the optional `species` parameter.
    pub species_index: Option<i32>,
}

/// The fertile window at set hours every day, in local time (minutes after
/// midnight). `end` before `start` crosses midnight; the same is all day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FertileHours {
    pub start_min: u16,
    pub end_min: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum PregnancySource {
    #[default]
    Manual,
    /// Started automatically from in-game conception.
    Conception,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Pregnancy {
    pub id: String,
    pub name: String,
    pub created_ms: i64,
    pub timeline: Timeline,
    pub baby_count: u32,
    /// Rolled in litter mode: the usual litter size then (wording, and
    /// Extra size only for litters bigger than that).
    pub litter: Option<u32>,
    pub kind: BodyKind,
    /// The carrying parent's species (defaults from the avatar profile).
    pub mother_species: String,
    pub partner: Partner,
    pub babies: Vec<Baby>,
    /// Trait reveal key -> when it was revealed.
    pub reveals: BTreeMap<String, i64>,
    pub source: PregnancySource,
    /// Avatar this pregnancy belongs to (per-avatar mode).
    pub avatar_id: Option<String>,
    pub world_name: Option<String>,
    pub ended_ms: Option<i64>,
    /// Ended with a birth (counts toward "kids together").
    pub born: bool,
    /// The in-game moment it came from (links it to the fun log).
    pub conceived_ms: Option<i64>,
    /// "girl" or "boy" per baby, rolled at conception (shown from week 20).
    pub genders: Vec<String>,
    /// Recent kicks (newest last, capped).
    pub kicks: Vec<KickEvent>,
    /// When a WooHoo woke the baby up (newest last, capped at `WAKES_KEPT`).
    pub wakes: Vec<WakeEvent>,
    /// When you wore it (its avatar, or one in its group) with VRChat linked,
    /// oldest first, capped at `WORN_KEPT`. The Movement chart greys out the
    /// rest. Empty for pregnancies from before this was kept.
    pub worn: Vec<WornSpan>,
    /// The baby's personality, if picked by hand (None: from the ID, `kick_mood()`).
    pub kick_mood: Option<crate::movement::KickMood>,
    /// Milestone keys already announced.
    pub milestones: Vec<String>,
    pub osc_hints: OscHints,
    /// Labor, once it has started (kept after the birth).
    pub labor: Option<crate::labor::Labor>,
    /// Eggs (`kind` Egg): when the laid eggs hatch, and when they did.
    pub hatch_ms: Option<i64>,
    pub hatched_ms: Option<i64>,
    /// Debug: made or changed by the debug tools, so it doesn't count toward
    /// achievements (see `achievements::real`).
    pub debug: bool,
}

impl Default for Pregnancy {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            created_ms: 0,
            timeline: Timeline::new(0, DurationMode::Realtime, 1.0, None),
            baby_count: 1,
            litter: None,
            kind: BodyKind::Human,
            mother_species: "human".into(),
            partner: Partner::default(),
            babies: vec![Baby::default()],
            reveals: BTreeMap::new(),
            source: PregnancySource::Manual,
            avatar_id: None,
            world_name: None,
            ended_ms: None,
            born: false,
            conceived_ms: None,
            genders: Vec::new(),
            kicks: Vec::new(),
            wakes: Vec::new(),
            worn: Vec::new(),
            kick_mood: None,
            milestones: Vec::new(),
            osc_hints: OscHints::default(),
            labor: None,
            hatch_ms: None,
            hatched_ms: None,
            debug: false,
        }
    }
}

impl Pregnancy {
    pub fn is_active(&self) -> bool {
        self.ended_ms.is_none()
    }

    /// The baby's personality: picked by hand, or from the ID.
    pub fn kick_mood(&self) -> crate::movement::KickMood {
        self.kick_mood.unwrap_or_else(|| crate::movement::mood_for(&self.id))
    }

    /// An egg pregnancy (the avatar's Eggs switch): no water breaking, the
    /// eggs are laid, then hatch later.
    pub fn eggs(&self) -> bool {
        self.kind == BodyKind::Egg
    }

    /// Laid eggs that haven't hatched yet.
    pub fn incubating(&self) -> bool {
        self.born && self.eggs() && self.hatched_ms.is_none()
    }

    /// Ended without a birth: left out of counts and achievements.
    pub fn stopped(&self) -> bool {
        self.ended_ms.is_some() && !self.born
    }

    /// Makes `babies` match `baby_count`, keeping existing entries.
    pub fn sync_babies(&mut self) {
        let n = self.baby_count.clamp(1, 8);
        self.baby_count = n;
        self.babies.truncate(n as usize);
        while self.babies.len() < n as usize {
            let index = self.babies.len() as u32;
            self.babies.push(Baby { index, ..Default::default() });
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AvatarProfile {
    pub id: String,
    pub name: Option<String>,
    /// The app picked the name (VRChat's files or log), so it may correct it.
    /// Names typed by the user are never changed.
    pub auto_name: bool,
    pub species: Option<String>,
    pub kind: Option<BodyKind>,
    /// How many babies on this avatar: a preset or a litter (both `None` =
    /// the default from Settings; `litter` wins if both are set).
    pub multiples: Option<Multiples>,
    pub litter: Option<Litter>,
    pub hide_belly: Option<bool>,
    pub belly_scale: Option<f64>,
    pub fetal_sounds: Option<bool>,
    /// Per-avatar mode: this avatar's pregnancy.
    pub pregnancy_id: Option<String>,
    /// Use the global pregnancy even in per-avatar mode.
    pub follow_global: bool,
    /// The group this avatar is in (avatars in a group share one pregnancy).
    pub group_id: Option<String>,
    /// Old way of sharing (before groups). Read from older files, turned
    /// into groups by `upgrade_links`, never written.
    #[serde(skip_serializing)]
    pub linked_to: Option<String>,
    /// Custom parameter names for this avatar: mapping key -> name.
    pub param_names: BTreeMap<String, String>,
    /// SPS socket choices for this avatar.
    pub sps: crate::sps::AvatarSps,
    pub last_seen_ms: i64,
    /// Parameter names this avatar has (from OSCQuery).
    pub params: Vec<String>,
}

impl AvatarProfile {
    /// VRChat showed Pregnancy System parameters on it (same rule as
    /// `hasSystem` in src/lib/avatars.ts). Not checked yet counts as no.
    pub fn has_system(&self) -> bool {
        self.params.iter().any(|n| n.starts_with("Pregnancy/") || self.param_names.values().any(|o| o == n))
    }
}

/// Avatars that share one pregnancy (per-avatar mode).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AvatarGroup {
    pub id: String,
    pub name: String,
    pub pregnancy_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct JournalEntry {
    pub id: String,
    pub time_ms: i64,
    pub pregnancy_id: Option<String>,
    /// "note", "milestone", "reveal", "event", "moment" (see `moments`)
    pub kind: String,
    pub title: String,
    pub text: String,
    /// Optional image as a data URL (screenshots, keepsakes).
    pub image: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Keepsake {
    pub id: String,
    pub pregnancy_id: String,
    pub baby_index: u32,
    pub trait_key: String,
    pub value: String,
    pub week: f64,
    pub time_ms: i64,
}

/// In-game fun during the grace period. The outcome is already rolled but
/// not shown until `reveal_ms`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PendingConception {
    pub time_ms: i64,
    pub reveal_ms: i64,
    pub chance: f64,
    pub cycle_day: f64,
    /// Hidden from the UI until the reveal.
    pub positive: bool,
    /// Babies, rolled at the moment of fun (hidden until about week 12).
    pub baby_count: u32,
    /// Rolled in litter mode: the usual litter size then (see `Pregnancy::litter`).
    pub litter: Option<u32>,
    pub partner: Partner,
    pub avatar_id: Option<String>,
    pub world_name: Option<String>,
    /// Every WooHoo in this wait, by its time (for the history).
    pub fun_times: Vec<i64>,
    /// A later WooHoo took, when the first didn't. Hidden until the reveal:
    /// the card stays on the first one, so it never gives the result away.
    pub later: Option<LaterTake>,
    /// Debug: a debug tool changed this wait (passed on to the pregnancy, as is
    /// a debug WooHoo that took).
    pub debug: bool,
}

/// The WooHoo that took, when it wasn't the first in the wait.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct LaterTake {
    pub time_ms: i64,
    pub partner: Partner,
    pub world_name: Option<String>,
}

/// One kick sent to the avatar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct KickEvent {
    pub time_ms: i64,
    pub strength: KickStrength,
    /// Your partner was in the instance (for journal moments).
    pub partner_here: bool,
    /// The world you were in.
    pub world: Option<String>,
    /// Debug: sent with the debug kick button.
    pub debug: bool,
}

/// Kicks kept per pregnancy (enough for "today" and "last kick").
pub const KICKS_KEPT: usize = 300;

/// A WooHoo (or giving) woke the baby up: busier for `movement::WAKE_MS`
/// after (the Movement chart shows it).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WakeEvent {
    pub time_ms: i64,
    /// Debug: from a debug WooHoo or the debug give button.
    pub debug: bool,
}

/// Wake-ups kept per pregnancy.
pub const WAKES_KEPT: usize = 100;

/// A stretch of time you wore a pregnancy's avatar.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WornSpan {
    pub from_ms: i64,
    pub to_ms: i64,
}

/// Wear stretches kept per pregnancy.
pub const WORN_KEPT: usize = 500;
/// Seen again within this long: the same stretch (a missed tick, a quick reload).
pub const WORN_GAP_MS: i64 = 30_000;

impl Pregnancy {
    /// Notes that it's worn right now. True when a new stretch started.
    pub fn note_worn(&mut self, now_ms: i64) -> bool {
        if let Some(last) = self.worn.last_mut() {
            if now_ms >= last.to_ms && now_ms - last.to_ms <= WORN_GAP_MS {
                last.to_ms = now_ms;
                return false;
            }
        }
        self.worn.push(WornSpan { from_ms: now_ms, to_ms: now_ms });
        let extra = self.worn.len().saturating_sub(WORN_KEPT);
        self.worn.drain(..extra);
        true
    }
}

/// One "something happened" moment, kept for partner stats.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FunEvent {
    pub time_ms: i64,
    pub partner_name: Option<String>,
    pub partner_user_id: Option<String>,
    pub avatar_id: Option<String>,
    pub world_name: Option<String>,
    /// It led to a pregnancy. None = not known yet, or from before this was saved.
    pub took: Option<bool>,
    /// The wait it was part of (its first WooHoo's time), saved at the reveal.
    pub wait_ms: Option<i64>,
    /// Debug: test buddies in the instance then. A WooHoo with nobody named
    /// goes when they do (see `testbuddy`).
    pub test_buddies_here: Vec<String>,
    /// While already pregnant: not a try, so never part of a wait or a result.
    pub already_pregnant: bool,
    /// "Only my partners" was on and it wasn't with one: not a try either.
    pub not_partner: bool,
    /// "We used protection" while waiting to find out: the wait was called
    /// off, so not a try either.
    pub protected: bool,
    /// Debug: a debug WooHoo, or helped by a debug tool (a debug person, a
    /// jumped cycle, a forced new session). Left out of achievements.
    pub debug: bool,
}

/// Someone you added to your partners (💞 on the Partners tab).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct MyPartner {
    pub name: String,
    pub user_id: Option<String>,
    pub added_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct RevealResult {
    pub time_ms: i64,
    /// When the fun happened.
    pub event_ms: i64,
    pub positive: bool,
    pub seen: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AppData {
    pub version: u32,
    pub settings: Settings,
    pub pregnancies: Vec<Pregnancy>,
    /// Global mode: the pregnancy shown on every avatar.
    pub active_pregnancy_id: Option<String>,
    pub avatars: BTreeMap<String, AvatarProfile>,
    /// Avatar groups by id (see `AvatarGroup`).
    pub groups: BTreeMap<String, AvatarGroup>,
    /// Remembered species answers: lowercased avatar name (or user id) -> species id.
    pub species_answers: BTreeMap<String, String>,
    /// Optional community avatar-name -> species table, imported by the user.
    pub community_species: BTreeMap<String, String>,
    pub journal: Vec<JournalEntry>,
    pub keepsakes: Vec<Keepsake>,
    pub instance: InstanceTracker,
    pub current_avatar_id: Option<String>,
    /// Grace periods in progress (one per owner in per-avatar mode, see `owner`).
    pub waiting: Vec<PendingConception>,
    pub last_reveal: Option<RevealResult>,
    pub fun_log: Vec<FunEvent>,
    /// Last value seen in-game for each sync parameter (re-sent on avatar change).
    pub sync_values: BTreeMap<String, f64>,
    /// Unlocked achievements: id -> when (see `achievements`).
    pub achievements: BTreeMap<String, i64>,
    /// Debug: achievements you'd only have with what the debug tools made
    /// (see `achievements::check`). Marked on the Me tab and left out of the
    /// count and the Share picture.
    pub test_achievements: Vec<String>,
    /// Debug: when the first test buddy was added (see `testbuddy`), until
    /// the last is removed.
    pub test_buddy_since: Option<i64>,
    /// Debug: the test buddies that are on, by user ID.
    pub test_buddies: Vec<String>,
    /// Debug: people added with the debug tools (`person_key`), so WooHoos
    /// with them don't count toward achievements. Cleared with debug mode.
    pub debug_people: Vec<String>,
    /// Debug: the cycle was jumped with the debug tools; WooHoos until then
    /// (one whole cycle later) don't count toward achievements.
    pub debug_cycle_until: Option<i64>,
    /// Your headset's height above the floor when standing, learned from
    /// SteamVR (see `posture`), so starting seated still counts as resting.
    pub vr_standing_m: Option<f32>,
    /// Your partners, added by hand (see `Settings::partners_only`).
    pub my_partners: Vec<MyPartner>,
    /// Pregnancies stopped or deleted (they're gone without a trace): only
    /// what's needed to flatten a belly VRChat kept (`belly_left_behind`) and
    /// for the chatbox's "stopped". The latest `STOPS_KEPT`.
    pub stops: Vec<Stop>,
}

/// A pregnancy that's gone (`AppData::stops`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Stop {
    pub id: String,
    pub avatar_id: Option<String>,
    pub ended_ms: i64,
}

pub const STOPS_KEPT: usize = 50;

impl AppData {
    pub fn new() -> Self {
        Self { version: DATA_VERSION, ..Default::default() }
    }

    pub fn pregnancy(&self, id: &str) -> Option<&Pregnancy> {
        self.pregnancies.iter().find(|p| p.id == id)
    }

    pub fn pregnancy_mut(&mut self, id: &str) -> Option<&mut Pregnancy> {
        self.pregnancies.iter_mut().find(|p| p.id == id)
    }

    /// The pregnancy that should show on this avatar right now.
    pub fn current_pregnancy(&self, avatar_id: Option<&str>) -> Option<&Pregnancy> {
        let id = self.current_pregnancy_id(avatar_id)?;
        self.pregnancy(&id).filter(|p| p.is_active())
    }

    /// Who holds the pregnancy this avatar shows: its group's id, or the
    /// avatar itself. A group id passed in comes back as is. `None` in
    /// global mode (everyone shares one).
    pub fn owner(&self, avatar_id: Option<&str>) -> Option<String> {
        if self.settings.sync_scope == SyncScope::Global {
            return None;
        }
        let id = avatar_id?;
        if self.groups.contains_key(id) {
            return Some(id.to_string());
        }
        match self.avatars.get(id).and_then(|p| p.group_id.as_deref()) {
            Some(g) if self.groups.contains_key(g) => Some(g.to_string()),
            _ => Some(id.to_string()),
        }
    }

    /// Avatars in a group, most recently worn first.
    pub fn group_members(&self, group_id: &str) -> Vec<String> {
        let mut m: Vec<&AvatarProfile> = self.avatars.values().filter(|a| a.group_id.as_deref() == Some(group_id)).collect();
        m.sort_by_key(|a| std::cmp::Reverse(a.last_seen_ms));
        m.into_iter().map(|a| a.id.clone()).collect()
    }

    /// Turns old avatar links (`linked_to`) into groups. Each chain of links
    /// becomes one group named after the avatar the others linked to, and
    /// takes over its pregnancy and grace period.
    pub fn upgrade_links(&mut self) {
        let ids: Vec<String> = self.avatars.keys().cloned().collect();
        for id in &ids {
            if self.avatars[id].linked_to.is_none() {
                continue;
            }
            // Follow the chain to its end (guards against loops).
            let mut root = id.clone();
            for _ in 0..8 {
                match self.avatars.get(&root).and_then(|p| p.linked_to.clone()) {
                    Some(next) if next != root && self.avatars.contains_key(&next) => root = next,
                    _ => break,
                }
            }
            if &root == id {
                continue;
            }
            let gid = match self.avatars[&root].group_id.clone() {
                Some(g) if self.groups.contains_key(&g) => g,
                _ => {
                    let g = format!("grp_{root}");
                    let r = self.avatars.get_mut(&root).unwrap();
                    let name = r.name.clone().unwrap_or_else(|| "Linked avatars".into());
                    let pregnancy_id = r.pregnancy_id.take();
                    r.group_id = Some(g.clone());
                    for w in &mut self.waiting {
                        if w.avatar_id.as_deref() == Some(root.as_str()) {
                            w.avatar_id = Some(g.clone());
                        }
                    }
                    self.groups.insert(g.clone(), AvatarGroup { id: g.clone(), name, pregnancy_id });
                    g
                }
            };
            self.avatars.get_mut(id).unwrap().group_id = Some(gid);
        }
        for a in self.avatars.values_mut() {
            a.linked_to = None;
        }
    }

    /// Avatars that show the same pregnancy as this one (including itself).
    pub fn linked_group(&self, avatar_id: &str) -> Vec<String> {
        let owner = self.owner(Some(avatar_id));
        self.avatars.keys().filter(|k| self.owner(Some(k)) == owner).cloned().collect()
    }

    /// The grace period that applies to this avatar, if any.
    pub fn pending_for(&self, avatar_id: Option<&str>) -> Option<&PendingConception> {
        let global = self.settings.sync_scope == SyncScope::Global;
        let owner = self.owner(avatar_id);
        self.waiting.iter().find(|w| global || w.avatar_id == owner)
    }

    pub fn current_pregnancy_id(&self, avatar_id: Option<&str>) -> Option<String> {
        let owner = self.owner(avatar_id);
        if let Some(g) = owner.as_deref().and_then(|o| self.groups.get(o)) {
            return g.pregnancy_id.clone();
        }
        let profile = owner.as_deref().and_then(|a| self.avatars.get(a));
        match self.settings.sync_scope {
            SyncScope::Global => self.active_pregnancy_id.clone(),
            SyncScope::PerAvatar => match profile {
                Some(p) if p.follow_global => self.active_pregnancy_id.clone(),
                Some(p) => p.pregnancy_id.clone(),
                // Unknown avatar (no OSC yet): show the global one in the UI.
                None if avatar_id.is_none() => self.active_pregnancy_id.clone(),
                None => None,
            },
        }
    }

    /// How many babies a pregnancy on this avatar rolls (profile override, else Settings).
    pub fn baby_odds(&self, avatar_id: Option<&str>) -> BabyOdds {
        let p = avatar_id.and_then(|a| self.avatars.get(a));
        match (p.and_then(|p| p.litter), p.and_then(|p| p.multiples)) {
            (Some(l), _) => BabyOdds::Litter(l),
            (None, Some(m)) => BabyOdds::Preset(m),
            (None, None) => self.settings.litter.map_or(BabyOdds::Preset(self.settings.multiples), BabyOdds::Litter),
        }
    }

    /// Effective belly settings for an avatar (profile overrides, else defaults).
    pub fn belly_settings(&self, avatar_id: Option<&str>) -> (bool, f64, Option<bool>) {
        let s = &self.settings;
        let p = avatar_id.and_then(|a| self.avatars.get(a));
        (
            p.and_then(|p| p.hide_belly).unwrap_or(s.hide_belly),
            p.and_then(|p| p.belly_scale).unwrap_or(s.belly_scale),
            p.and_then(|p| p.fetal_sounds).or(s.fetal_sounds),
        )
    }

    /// The user's species on this avatar (profile first, then the global default).
    pub fn user_species(&self, avatar_id: Option<&str>) -> String {
        avatar_id
            .and_then(|a| self.avatars.get(a))
            .and_then(|p| p.species.clone())
            .unwrap_or_else(|| self.settings.user_species.clone())
    }

    /// Links a pregnancy as current for the scope in use.
    pub fn set_current(&mut self, avatar_id: Option<&str>, preg_id: Option<String>) {
        match (self.settings.sync_scope, avatar_id) {
            (SyncScope::PerAvatar, Some(a)) => {
                let a = self.owner(Some(a)).unwrap_or_else(|| a.to_string());
                if let Some(g) = self.groups.get_mut(&a) {
                    g.pregnancy_id = preg_id;
                    return;
                }
                let p = self.avatars.entry(a.clone()).or_insert_with(|| AvatarProfile { id: a.to_string(), ..Default::default() });
                if p.follow_global {
                    self.active_pregnancy_id = preg_id;
                } else {
                    p.pregnancy_id = preg_id;
                }
            }
            _ => self.active_pregnancy_id = preg_id,
        }
    }
}

/// Short random-looking id (time + counter), good enough for local records.
pub fn new_id(prefix: &str) -> String {
    use std::sync::atomic::{AtomicU32, Ordering};
    static N: AtomicU32 = AtomicU32::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}_{:x}{:04x}", crate::now_ms(), n & 0xffff)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_pregnancy_global_vs_per_avatar() {
        let mut d = AppData::new();
        d.pregnancies.push(Pregnancy { id: "g".into(), ..Default::default() });
        d.pregnancies.push(Pregnancy { id: "a".into(), ..Default::default() });
        d.active_pregnancy_id = Some("g".into());
        d.avatars.insert("avtr_1".into(), AvatarProfile { id: "avtr_1".into(), pregnancy_id: Some("a".into()), ..Default::default() });

        assert_eq!(d.current_pregnancy(Some("avtr_1")).unwrap().id, "g");
        d.settings.sync_scope = SyncScope::PerAvatar;
        assert_eq!(d.current_pregnancy(Some("avtr_1")).unwrap().id, "a");
        assert!(d.current_pregnancy(Some("avtr_unknown")).is_none());
        d.avatars.get_mut("avtr_1").unwrap().follow_global = true;
        assert_eq!(d.current_pregnancy(Some("avtr_1")).unwrap().id, "g");
    }

    #[test]
    fn linked_avatars_share_a_pregnancy() {
        let mut d = AppData::new();
        d.settings.sync_scope = SyncScope::PerAvatar;
        for id in ["a", "b", "c"] {
            d.avatars.insert(id.into(), AvatarProfile { id: id.into(), ..Default::default() });
        }
        d.groups.insert("g".into(), AvatarGroup { id: "g".into(), name: "Fluffs".into(), pregnancy_id: None });
        d.avatars.get_mut("a").unwrap().group_id = Some("g".into());
        d.avatars.get_mut("b").unwrap().group_id = Some("g".into());
        d.pregnancies.push(Pregnancy { id: "p".into(), ..Default::default() });
        // Starting it on one avatar puts it on the whole group.
        d.set_current(Some("b"), Some("p".into()));
        assert_eq!(d.current_pregnancy(Some("a")).unwrap().id, "p");
        assert_eq!(d.current_pregnancy(Some("b")).unwrap().id, "p");
        assert!(d.current_pregnancy(Some("c")).is_none());
        let mut g = d.linked_group("a");
        g.sort();
        assert_eq!(g, vec!["a", "b"]);
    }

    #[test]
    fn wear_stretches_join_up_and_are_capped() {
        let mut p = Pregnancy::default();
        assert!(p.note_worn(0));
        assert!(!p.note_worn(1_000));
        assert!(!p.note_worn(1_000 + WORN_GAP_MS));
        assert_eq!(p.worn, vec![WornSpan { from_ms: 0, to_ms: 1_000 + WORN_GAP_MS }]);
        // Took it off for a while.
        assert!(p.note_worn(10 * 60_000));
        assert_eq!(p.worn.len(), 2);
        for i in 0..WORN_KEPT as i64 {
            p.note_worn(3_600_000 * (i + 1));
        }
        assert_eq!(p.worn.len(), WORN_KEPT);
    }

    #[test]
    fn old_links_become_groups() {
        let mut d = AppData::new();
        d.settings.sync_scope = SyncScope::PerAvatar;
        d.pregnancies.push(Pregnancy { id: "p".into(), ..Default::default() });
        d.avatars.insert("a".into(), AvatarProfile { id: "a".into(), name: Some("Bun".into()), pregnancy_id: Some("p".into()), ..Default::default() });
        d.avatars.insert("b".into(), AvatarProfile { id: "b".into(), linked_to: Some("a".into()), ..Default::default() });
        d.avatars.insert("c".into(), AvatarProfile { id: "c".into(), linked_to: Some("b".into()), ..Default::default() });
        // A loop doesn't hang.
        d.avatars.insert("x".into(), AvatarProfile { id: "x".into(), linked_to: Some("y".into()), ..Default::default() });
        d.avatars.insert("y".into(), AvatarProfile { id: "y".into(), linked_to: Some("x".into()), ..Default::default() });
        d.waiting.push(PendingConception { avatar_id: Some("a".into()), ..Default::default() });
        d.upgrade_links();
        let g = d.owner(Some("c")).unwrap();
        assert_eq!(d.owner(Some("a")).as_deref(), Some(g.as_str()));
        assert_eq!(d.groups[&g].name, "Bun");
        assert_eq!(d.current_pregnancy(Some("b")).unwrap().id, "p");
        assert_eq!(d.waiting[0].avatar_id.as_deref(), Some(g.as_str()));
        assert!(d.avatars.values().all(|a| a.linked_to.is_none()));
        // Never written back out.
        assert!(!serde_json::to_string(&d).unwrap().contains("linkedTo"));
    }

    #[test]
    fn ended_pregnancy_is_not_current() {
        let mut d = AppData::new();
        d.pregnancies.push(Pregnancy { id: "g".into(), ended_ms: Some(5), ..Default::default() });
        d.active_pregnancy_id = Some("g".into());
        assert!(d.current_pregnancy(None).is_none());
    }

    #[test]
    fn profile_overrides() {
        let mut d = AppData::new();
        d.settings.belly_scale = 1.0;
        d.avatars.insert("x".into(), AvatarProfile { id: "x".into(), belly_scale: Some(0.8), species: Some("fox".into()), ..Default::default() });
        assert_eq!(d.belly_settings(Some("x")).1, 0.8);
        assert_eq!(d.belly_settings(Some("y")).1, 1.0);
        assert_eq!(d.user_species(Some("x")), "fox");
        assert_eq!(d.user_species(None), "human");
    }

    #[test]
    fn sync_babies() {
        let mut p = Pregnancy { baby_count: 3, ..Default::default() };
        p.babies[0].name = Some("Keep".into());
        p.sync_babies();
        assert_eq!(p.babies.len(), 3);
        assert_eq!(p.babies[2].index, 2);
        p.baby_count = 1;
        p.sync_babies();
        assert_eq!(p.babies[0].name.as_deref(), Some("Keep"));
    }

    #[test]
    fn empty_json_loads_with_defaults() {
        let d: AppData = serde_json::from_str("{}").unwrap();
        assert_eq!(d.settings.hybrid_chance, 0.05);
    }
}
