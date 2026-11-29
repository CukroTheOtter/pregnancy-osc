//! Feel it (Settings > Feel it): kicks, contractions, the water breaking and
//! the birth as vibration, on toys through OGB and on SteamVR controllers.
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
}

impl Default for HapticSettings {
    fn default() -> Self {
        Self { ogb: false, ogb_strength: 1.0, controllers: false, controller_strength: 0.6, hand: Hand::Both, kicks: true, contractions: true, moments: true }
    }
}

impl HapticSettings {
    pub fn any_on(&self) -> bool {
        self.ogb || self.controllers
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
