//! Feel it (Settings > Feel it): kicks, contractions, the water breaking and
//! the birth as vibration, on toys through OGB, on SteamVR controllers, and on
//! a PiShock (vibrate; shocks only for big moments, opt-in, with hard limits).
//!
//! OGB: the app sends `PregnancyOSC/<channel>` (0 to 1) straight to OGB's OSC
//! port (found over OSCQuery). They're not avatar parameters: nothing is added
//! to the avatar, VRChat never sees them, and the user points a toy at one in
//! OGB (an Avatar Parameter link). OGB forgets every value on an avatar change,
//! so a level that's on is sent again each second.

use crate::movement::KickStrength;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Hand {
    #[default]
    Both,
    Left,
    Right,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HapticSettings {
    /// Send to OGB (OscGoesBrrr), for toys.
    pub ogb: bool,
    /// You've read the toys' safety warning.
    pub ogb_warned: bool,
    /// 0 to 1: scales what OGB gets.
    pub ogb_strength: f32,
    /// Buzz SteamVR controllers.
    pub controllers: bool,
    /// 0 to 1: scales the controller buzz.
    pub controller_strength: f32,
    pub hand: Hand,
    /// What to feel.
    pub kicks: bool,
    pub contractions: bool,
    /// The water breaking and the birth.
    pub moments: bool,
    pub pishock: PiShockSettings,
}

impl Default for HapticSettings {
    fn default() -> Self {
        Self {
            ogb: false,
            ogb_warned: false,
            ogb_strength: 1.0,
            controllers: false,
            controller_strength: 0.6,
            hand: Hand::Both,
            kicks: true,
            contractions: true,
            moments: true,
            pishock: PiShockSettings::default(),
        }
    }
}

impl HapticSettings {
    pub fn any_on(&self) -> bool {
        self.ogb || self.controllers || self.pishock.on
    }
}

/// How the app reaches the shocker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ShockerLink {
    /// PiShock's web API (username, API key, share code). Whole seconds only.
    #[default]
    PiShockWeb,
    /// A PiShock hub plugged into this PC by USB (its Serial API). No internet.
    PiShockUsb,
    /// OpenShock's API (an API token and a shocker).
    OpenShock,
}

impl ShockerLink {
    /// Only whole seconds (PiShock's web API).
    pub fn whole_seconds(self) -> bool {
        self == ShockerLink::PiShockWeb
    }
}

/// The shocker: PiShock (web or USB) or OpenShock (`pishock` in the save for
/// older versions). The account details are kept apart from the settings,
/// never in backups. Shocks also need arming each time the app starts (not saved).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PiShockSettings {
    pub on: bool,
    pub link: ShockerLink,
    /// You've read the safety warning.
    pub warned: bool,
    /// 1 to 100: a big kick's vibration (smaller kicks are softer).
    pub vibrate: u8,
    /// 1 to `SHOCK_HARD_MAX`: the shock's intensity.
    pub shock_max: u8,
    /// Which big moments may shock (once armed): contractions; the water breaking and the birth.
    pub shock_contractions: bool,
    pub shock_moments: bool,
}

impl Default for PiShockSettings {
    fn default() -> Self {
        Self { on: false, link: ShockerLink::default(), warned: false, vibrate: 30, shock_max: 5, shock_contractions: false, shock_moments: true }
    }
}

/// The app never shocks harder than this, whatever the settings say.
pub const SHOCK_HARD_MAX: u8 = 50;
/// A shock is always this long (ms).
pub const SHOCK_MS: u32 = 1_000;
/// The shortest buzz (OpenShock's minimum).
pub const MIN_MS: u32 = 300;
/// The longest vibration the app sends (ms).
pub const VIBRATE_MAX_MS: u32 = 2_000;
/// Nothing goes to the shocker more often than this.
pub const PI_GAP_MS: i64 = 3_000;
/// At most one shock in this long...
pub const SHOCK_GAP_MS: i64 = 60_000;
/// ...and at most this many an hour. Past either, it vibrates instead.
pub const SHOCKS_PER_HOUR: usize = 10;
/// A command older than this when it would be sent is dropped (never late).
pub const PI_STALE_MS: i64 = 3_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PiOp {
    Shock,
    Vibrate,
    Beep,
    /// Stop whatever is running (USB and OpenShock; the web API has no stop).
    Stop,
}

impl PiOp {
    /// PiShock web's `Op` number (None: it has no stop).
    pub fn web_code(self) -> Option<u8> {
        match self {
            PiOp::Shock => Some(0),
            PiOp::Vibrate => Some(1),
            PiOp::Beep => Some(2),
            PiOp::Stop => None,
        }
    }

    /// PiShock USB's `op`.
    pub fn usb_name(self) -> &'static str {
        match self {
            PiOp::Shock => "shock",
            PiOp::Vibrate => "vibrate",
            PiOp::Beep => "beep",
            PiOp::Stop => "end",
        }
    }

    /// OpenShock's control `type`.
    pub fn openshock_name(self) -> &'static str {
        match self {
            PiOp::Shock => "Shock",
            PiOp::Vibrate => "Vibrate",
            PiOp::Beep => "Sound",
            PiOp::Stop => "Stop",
        }
    }
}

/// One shocker command, already inside the limits.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PiCmd {
    pub op: PiOp,
    /// 1 to 100 (to `SHOCK_HARD_MAX` for shocks; 0 for beep and stop).
    pub intensity: u8,
    pub ms: u32,
}

impl PiCmd {
    pub const STOP: PiCmd = PiCmd { op: PiOp::Stop, intensity: 0, ms: 0 };

    /// The limits, whatever made it: shocks at most `SHOCK_HARD_MAX` for
    /// `SHOCK_MS`, vibration at most 100 for `VIBRATE_MAX_MS`.
    pub fn safe(self) -> Self {
        match self.op {
            PiOp::Shock => PiCmd { op: PiOp::Shock, intensity: self.intensity.clamp(1, SHOCK_HARD_MAX), ms: SHOCK_MS },
            PiOp::Vibrate => PiCmd { op: PiOp::Vibrate, intensity: self.intensity.clamp(1, 100), ms: self.ms.clamp(MIN_MS, VIBRATE_MAX_MS) },
            PiOp::Beep => PiCmd { op: PiOp::Beep, intensity: 0, ms: SHOCK_MS },
            PiOp::Stop => PiCmd::STOP,
        }
    }

    /// Whole seconds for PiShock's web API (rounded up, at least 1).
    pub fn secs(self) -> u32 {
        self.ms.div_ceil(1000).max(1)
    }
}

/// What a feel does on the shocker. Shocks only for big moments, only while
/// armed, only when that moment is ticked; otherwise it vibrates. Kicks are
/// short buzzes (a whole second on PiShock's web API).
pub fn pishock_cmd(f: Feel, s: &PiShockSettings, armed: bool) -> PiCmd {
    let vib = |share: f32, ms: u32| PiCmd { op: PiOp::Vibrate, intensity: ((s.vibrate as f32 * share).round() as u8).max(1), ms };
    let shock = PiCmd { op: PiOp::Shock, intensity: s.shock_max, ms: SHOCK_MS };
    let cmd = match f {
        Feel::Kick(KickStrength::Weak) => vib(0.5, 300),
        Feel::Kick(KickStrength::Strong) => vib(0.75, 500),
        Feel::Kick(KickStrength::Extreme) => vib(1.0, 800),
        Feel::Contraction if armed && s.shock_contractions => shock,
        Feel::WaterBroke | Feel::Birth if armed && s.shock_moments => shock,
        Feel::Contraction | Feel::WaterBroke | Feel::Birth => vib(1.0, VIBRATE_MAX_MS),
    };
    cmd.safe()
}

/// Spaces shocker commands out and counts shocks (see the limits above).
#[derive(Debug, Default)]
pub struct PiLimiter {
    last_ms: Option<i64>,
    shocks: Vec<i64>,
}

impl PiLimiter {
    /// The command to send now, if any: too soon after the last one, nothing;
    /// a shock past its limits vibrates instead.
    pub fn allow(&mut self, cmd: PiCmd, vibrate: u8, now_ms: i64) -> Option<PiCmd> {
        if self.last_ms.is_some_and(|t| now_ms - t < PI_GAP_MS) {
            return None;
        }
        let mut cmd = cmd.safe();
        if cmd.op == PiOp::Shock {
            self.shocks.retain(|&t| now_ms - t < 3_600_000);
            let too_soon = self.shocks.last().is_some_and(|&t| now_ms - t < SHOCK_GAP_MS);
            if too_soon || self.shocks.len() >= SHOCKS_PER_HOUR {
                cmd = PiCmd { op: PiOp::Vibrate, intensity: vibrate, ms: VIBRATE_MAX_MS }.safe();
            } else {
                self.shocks.push(now_ms);
            }
        }
        self.last_ms = Some(now_ms);
        Some(cmd)
    }

    /// A test shock: allowed now only within the same limits (it counts
    /// toward them). Otherwise why not, in plain words.
    pub fn try_shock(&mut self, now_ms: i64) -> Result<(), String> {
        if self.last_ms.is_some_and(|t| now_ms - t < PI_GAP_MS) {
            return Err("Too soon after the last one. Try again in a few seconds.".into());
        }
        self.shocks.retain(|&t| now_ms - t < 3_600_000);
        if let Some(&t) = self.shocks.last().filter(|&&t| now_ms - t < SHOCK_GAP_MS) {
            return Err(format!("At most one shock a minute: wait {} more seconds.", (SHOCK_GAP_MS - (now_ms - t) + 999) / 1000));
        }
        if self.shocks.len() >= SHOCKS_PER_HOUR {
            return Err(format!("That's {SHOCKS_PER_HOUR} shocks this hour, the most the app sends."));
        }
        self.shocks.push(now_ms);
        self.last_ms = Some(now_ms);
        Ok(())
    }
}

/// Something to feel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Feel {
    Kick(KickStrength),
    Contraction,
    WaterBroke,
    Birth,
}

/// OGB's parameters, one per kind of feel (plus `All`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    Kick,
    Contraction,
    Moment,
}

pub const CHANNELS: [Channel; 3] = [Channel::Kick, Channel::Contraction, Channel::Moment];

impl Channel {
    /// The address sent to OGB.
    pub fn address(self) -> &'static str {
        match self {
            Channel::Kick => "/avatar/parameters/PregnancyOSC/Kick",
            Channel::Contraction => "/avatar/parameters/PregnancyOSC/Contraction",
            Channel::Moment => "/avatar/parameters/PregnancyOSC/Moment",
        }
    }
}

/// The highest of the channels.
pub const ALL_ADDRESS: &str = "/avatar/parameters/PregnancyOSC/All";

impl Feel {
    pub fn channel(self) -> Channel {
        match self {
            Feel::Kick(_) => Channel::Kick,
            Feel::Contraction => Channel::Contraction,
            Feel::WaterBroke | Feel::Birth => Channel::Moment,
        }
    }

    /// Turned on in the settings (which outputs is up to the caller).
    pub fn wanted(self, s: &HapticSettings) -> bool {
        match self.channel() {
            Channel::Kick => s.kicks,
            Channel::Contraction => s.contractions,
            Channel::Moment => s.moments,
        }
    }
}

/// One buzz: `at_ms` after the start, for `ms`, at `level` (0 to 1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Buzz {
    pub at_ms: i64,
    pub ms: i64,
    pub level: f32,
}

const fn buzz(at_ms: i64, ms: i64, level: f32) -> Buzz {
    Buzz { at_ms, ms, level }
}

/// How each feel buzzes.
pub fn pattern(f: Feel) -> Vec<Buzz> {
    match f {
        Feel::Kick(KickStrength::Weak) => vec![buzz(0, 140, 0.35)],
        Feel::Kick(KickStrength::Strong) => vec![buzz(0, 200, 0.7)],
        // A double kick.
        Feel::Kick(KickStrength::Extreme) => vec![buzz(0, 200, 1.0), buzz(320, 240, 1.0)],
        // A wave over a contraction (labor::CONTRACTION_MS): up, a peak, down.
        Feel::Contraction => {
            let steps = 30;
            (0..steps)
                .map(|i| {
                    let t = i as f32 / (steps - 1) as f32;
                    let wave = (t * std::f32::consts::PI).sin();
                    buzz(i as i64 * 1000, 1000, 0.15 + 0.7 * wave)
                })
                .collect()
        }
        // A trickle: three, fading.
        Feel::WaterBroke => vec![buzz(0, 300, 0.8), buzz(500, 300, 0.55), buzz(1000, 400, 0.3)],
        // A heartbeat, then a long hug.
        Feel::Birth => {
            let mut out = Vec::new();
            for beat in 0..4 {
                let t = beat * 800;
                out.push(buzz(t, 120, 0.6));
                out.push(buzz(t + 220, 120, 0.4));
            }
            out.push(buzz(3400, 1500, 0.9));
            out
        }
    }
}

/// OGB reads values on its own clock and the engine ticks every 200 ms, so a
/// buzz shorter than this could be missed: OGB gets at least this long.
pub const OGB_MIN_MS: i64 = 400;
/// A level that's on is sent again this often (OGB forgets on avatar changes).
pub const OGB_RESEND_MS: i64 = 1000;

/// What's playing on OGB's channels.
#[derive(Debug, Default)]
pub struct Player {
    /// (channel, start, buzz).
    playing: Vec<(Channel, i64, Buzz)>,
}

impl Player {
    pub fn play(&mut self, f: Feel, now_ms: i64) {
        let c = f.channel();
        self.playing.extend(pattern(f).into_iter().map(|b| (c, now_ms, b)));
    }

    /// Each channel's level now (0 to 1, in `CHANNELS` order). Finished buzzes go.
    pub fn levels(&mut self, now_ms: i64) -> [f32; 3] {
        self.playing.retain(|(_, start, b)| now_ms < start + b.at_ms + b.ms.max(OGB_MIN_MS));
        let mut out = [0.0f32; 3];
        for (c, start, b) in &self.playing {
            let from = start + b.at_ms;
            if now_ms >= from && now_ms < from + b.ms.max(OGB_MIN_MS) {
                let i = CHANNELS.iter().position(|x| x == c).unwrap_or(0);
                out[i] = out[i].max(b.level);
            }
        }
        out
    }

    pub fn idle(&self) -> bool {
        self.playing.is_empty()
    }

    pub fn stop(&mut self) {
        self.playing.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pishock_shocks_only_for_big_moments_when_armed() {
        let s = PiShockSettings { shock_contractions: true, shock_moments: true, shock_max: 20, vibrate: 40, ..Default::default() };
        // Kicks only ever vibrate, softer for smaller kicks.
        for k in [KickStrength::Weak, KickStrength::Strong, KickStrength::Extreme] {
            assert_eq!(pishock_cmd(Feel::Kick(k), &s, true).op, PiOp::Vibrate);
        }
        assert_eq!(pishock_cmd(Feel::Kick(KickStrength::Weak), &s, true).intensity, 20);
        // Not armed: big moments vibrate too.
        for f in [Feel::Contraction, Feel::WaterBroke, Feel::Birth] {
            assert_eq!(pishock_cmd(f, &s, false).op, PiOp::Vibrate);
            assert_eq!(pishock_cmd(f, &s, true), PiCmd { op: PiOp::Shock, intensity: 20, ms: SHOCK_MS });
        }
        // Each moment has its own tick.
        let only_moments = PiShockSettings { shock_contractions: false, ..s.clone() };
        assert_eq!(pishock_cmd(Feel::Contraction, &only_moments, true).op, PiOp::Vibrate);
        assert_eq!(pishock_cmd(Feel::Birth, &only_moments, true).op, PiOp::Shock);
    }

    #[test]
    fn pishock_limits_hold_whatever_the_settings() {
        let wild = PiShockSettings { shock_max: 100, vibrate: 255, shock_moments: true, ..Default::default() };
        let c = pishock_cmd(Feel::Birth, &wild, true);
        assert_eq!((c.intensity, c.ms), (SHOCK_HARD_MAX, SHOCK_MS));
        let v = PiCmd { op: PiOp::Vibrate, intensity: 0, ms: 15_000 }.safe();
        assert_eq!((v.intensity, v.ms), (1, VIBRATE_MAX_MS));
        assert_eq!(PiCmd { op: PiOp::Shock, intensity: 90, ms: 15_000 }.safe().ms, SHOCK_MS);
        assert_eq!(PiCmd { op: PiOp::Vibrate, intensity: 10, ms: 1 }.safe().ms, MIN_MS);
        // The web API only takes whole seconds: a short kick is a second there.
        assert_eq!(pishock_cmd(Feel::Kick(KickStrength::Weak), &wild, false).secs(), 1);
        assert_eq!(PiCmd::STOP.safe(), PiCmd::STOP);
    }

    #[test]
    fn test_shocks_count_and_are_refused_past_the_limits() {
        let mut l = PiLimiter::default();
        assert!(l.try_shock(0).is_ok());
        assert!(l.try_shock(PI_GAP_MS).unwrap_err().contains("one shock a minute"));
        // A test shock counts for the real ones too.
        let shock = PiCmd { op: PiOp::Shock, intensity: 10, ms: SHOCK_MS };
        assert_eq!(l.allow(shock, 30, 2 * PI_GAP_MS).unwrap().op, PiOp::Vibrate);
        let mut l = PiLimiter::default();
        for i in 0..SHOCKS_PER_HOUR as i64 {
            assert!(l.try_shock(i * SHOCK_GAP_MS).is_ok());
        }
        assert!(l.try_shock(SHOCKS_PER_HOUR as i64 * SHOCK_GAP_MS).unwrap_err().contains("this hour"));
    }

    #[test]
    fn pishock_spacing_and_shock_caps() {
        let shock = PiCmd { op: PiOp::Shock, intensity: 10, ms: SHOCK_MS };
        let mut l = PiLimiter::default();
        assert_eq!(l.allow(shock, 30, 0).unwrap().op, PiOp::Shock);
        // Too soon for anything.
        assert!(l.allow(shock, 30, PI_GAP_MS - 1).is_none());
        // Soon enough to send, too soon to shock again: vibrates.
        assert_eq!(l.allow(shock, 30, PI_GAP_MS).unwrap().op, PiOp::Vibrate);
        // An hour's worth of shocks, a minute apart, then no more.
        let mut l = PiLimiter::default();
        let mut shocks = 0;
        for i in 0..20 {
            if l.allow(shock, 30, i * SHOCK_GAP_MS).unwrap().op == PiOp::Shock {
                shocks += 1;
            }
        }
        assert_eq!(shocks, SHOCKS_PER_HOUR);
    }

    #[test]
    fn patterns_fit_and_stay_in_range() {
        for f in [Feel::Kick(KickStrength::Weak), Feel::Kick(KickStrength::Strong), Feel::Kick(KickStrength::Extreme), Feel::Contraction, Feel::WaterBroke, Feel::Birth] {
            let p = pattern(f);
            assert!(!p.is_empty());
            assert!(p.iter().all(|b| (0.0..=1.0).contains(&b.level) && b.ms > 0 && b.at_ms >= 0), "{f:?}");
        }
        let c = pattern(Feel::Contraction);
        let end = c.last().map(|b| b.at_ms + b.ms).unwrap();
        assert_eq!(end, crate::labor::CONTRACTION_MS, "a contraction's wave lasts as long as the contraction");
    }

    #[test]
    fn ogb_holds_short_buzzes_long_enough() {
        let mut p = Player::default();
        p.play(Feel::Kick(KickStrength::Weak), 1000);
        assert_eq!(p.levels(1000), [0.35, 0.0, 0.0]);
        // Past the 140 ms buzz, still on for OGB.
        assert_eq!(p.levels(1000 + 300)[0], 0.35);
        assert_eq!(p.levels(1000 + OGB_MIN_MS), [0.0; 3]);
        assert!(p.idle());
    }

    #[test]
    fn channels_are_apart_and_settings_pick() {
        let mut p = Player::default();
        p.play(Feel::Birth, 0);
        p.play(Feel::Kick(KickStrength::Strong), 0);
        let l = p.levels(10);
        assert_eq!(l[0], 0.7);
        assert_eq!(l[2], 0.6);
        let s = HapticSettings { kicks: false, ..Default::default() };
        assert!(!Feel::Kick(KickStrength::Weak).wanted(&s));
        assert!(Feel::Birth.wanted(&s));
        assert!(!s.any_on(), "both outputs start off");
    }
}
