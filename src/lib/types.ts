// Mirrors crates/pregsys-core/src/model.rs (camelCase on disk).

export type DurationMode = "realtime" | "accelerated" | "custom";
export type SyncScope = "global" | "perAvatar";
export type SpoilerMode = "surprise" | "hints" | "all";
export type ThemeMode = "system" | "light" | "dark" | "black";
export type BodyKind = "human" | "furry" | "egg";
export type ResetKind = "avatars" | "pregnancies" | "partners" | "achievements" | "settings" | "everything";
export type PartnerStatus = "guessed" | "confirmed" | "unknown" | "manual" | "random";
export type SpeciesSource = "guess" | "confirmed" | "fallback" | "manual";
export type BabyMode = "rolled" | "manual";
export type PregnancySource = "manual" | "conception";
export type Multiples = "realistic" | "playful" | "lots";
/** The fertile window at set hours every day, local time, minutes after midnight (end before start crosses midnight). */
export interface FertileHours {
  startMin: number;
  endMin: number;
}
/** A baby's personality (pregsys-core `movement::KickMood`). */
export type KickMood = "sleepy" | "calm" | "wiggly" | "bouncy";
export type LitterSpread = "little" | "some" | "lots";
/** Litter mode: litters of about `usual` (1 to 8), varying by `spread` (pregsys-core `Litter`). */
export interface Litter {
  usual: number;
  spread: LitterSpread;
}
export type GenderMode = "off" | "random";
export type KickStrength = "weak" | "strong" | "extreme";
export type KickChartStyle = "line" | "dots" | "bars";
export type KickFrequency = "calm" | "normal" | "active";
export type HoleType = "vaginal" | "anal" | "oral" | "other";
/** What kind of SPS plug it is, guessed from its name (pregsys-core `sps::PlugType`). */
export type PlugType = "body" | "toy" | "other";

export interface Timeline {
  startMs: number;
  durationMs: number;
  mode: DurationMode;
  speed: number;
  pausedAtMs: number | null;
  pausedTotalMs: number;
}

export interface Theme {
  /** strawberry, lavender, mint, peach or sky (see src/app.css). */
  palette: string;
  mode: ThemeMode;
  /** Your own accent color, used when customAccent is on. */
  accent: string;
  customAccent?: boolean;
  /** Your own background color (null = follows the accent). */
  background?: string | null;
}

export interface OscSettings {
  enabled: boolean;
  useOscquery: boolean;
  sendHost: string;
  sendPort: number;
  recvPort: number;
}

export interface ChatMessage {
  on: boolean;
  text: string;
}

export interface ChatboxSettings {
  enabled: boolean;
  sound: boolean;
  showSeconds: number;
  status: boolean;
  statusText: string;
  statusPartner: boolean;
  /** Keep the status on while the belly is hidden (off: no status then). */
  statusWhenHidden?: boolean;
  messages: Record<string, ChatMessage>;
  debug: Record<string, boolean>;
}

export type LaborStart = "random" | "dueDate" | "manual";

/** VRChat's instance types (see pregsys-core/src/safety.rs). */
export type InstanceKind = "public" | "groupPublic" | "friendsPlus" | "groupPlus" | "friends" | "group" | "invitePlus" | "invite";

/** Settings > Safety: where the belly is hidden and labor waits. */
export interface SafetySettings {
  hideBellyIn: InstanceKind[];
  laborWaitsIn: InstanceKind[];
  /** The belly is hidden while VRChat's Safe Mode (the panic button) is on. */
  hideInSafeMode?: boolean;
}

/** Where notifications show in your headset. SteamVR is only the fallback (see model.rs VrNotices). */
export interface VrNotices {
  xsoverlay: boolean;
  ovrToolkit: boolean;
  steamvr: boolean;
}
export type VrTarget = "xsoverlay" | "ovrToolkit" | "steamvr";

/** Feel it: kicks and labor as vibration (toys through OGB, SteamVR controllers). */
export interface HapticSettings {
  ogb: boolean;
  /** The toys' safety warning was read. */
  ogbWarned?: boolean;
  /** 0 to 1. */
  ogbStrength: number;
  /** Toys: each buzz lasts this much longer (ms, 0 to 3000). */
  ogbHoldMs: number;
  /** Toys: the held part eases off. */
  ogbFade: boolean;
  controllers: boolean;
  /** 0 to 1. */
  controllerStrength: number;
  hand: "both" | "left" | "right";
  kicks: boolean;
  contractions: boolean;
  /** The water breaking and the birth. */
  moments: boolean;
  pishock: PiShockSettings;
}

/** PiShock (its account details are kept apart, never in the save or backups). */
/** How the app reaches the shocker. */
export type ShockerLink = "piShockWeb" | "piShockUsb" | "openShock";

export interface PiShockSettings {
  on: boolean;
  link: ShockerLink;
  /** The safety warning was read. */
  warned: boolean;
  /** 1 to 100: a big kick's vibration. */
  vibrate: number;
  /** 1 to SHOCK_HARD_MAX (haptics.rs). */
  shockMax: number;
  shockContractions: boolean;
  shockMoments: boolean;
}

export type PiOp = "shock" | "vibrate" | "beep" | "stop";

/** What one shocker does. New ones never shock until allowed. */
export interface ShockerRole {
  on: boolean;
  kicks: boolean;
  contractions: boolean;
  /** The water breaking and the birth. */
  moments: boolean;
  /** May shock (once armed); otherwise it vibrates. */
  shocks: boolean;
}

/** One shocker in the list. */
export interface ShockerView {
  key: string;
  link: ShockerLink;
  name: string;
  /** Which one it is (a hub id, an OpenShock id, or the end of a share code). */
  label: string;
  /** The hub or OpenShock id (never a share code). */
  id?: string | null;
  role: ShockerRole;
}

/** The shocker's saved details as the UI sees them (never a key or token). */
export interface ShockerAccount {
  username: string;
  hasKey: boolean;
  hasToken: boolean;
  /** A self-hosted OpenShock server (empty: openshock.app). */
  openshockServer: string;
  shockers: ShockerView[];
}

/** A change to the login details: only the fields that are set change. */
export interface ShockerAccountUpdate {
  username?: string;
  apikey?: string;
  openshockToken?: string;
  openshockServer?: string;
}

export interface FoundShocker {
  id: string;
  name: string;
  paused: boolean;
}

export interface LaborSettings {
  start: LaborStart;
  /** Start labor by this week if it hasn't started (null = off). */
  induceWeek: number | null;
  /** Real minutes from the first contraction to the birth. */
  minutes: number;
  waitsForPartner: boolean;
  /** A WooHoo from week 37 can start labor. */
  woohooStarts?: boolean;
  /** Early labor shows nothing on the avatar: the first sign is the water breaking. */
  quietEarly?: boolean;
  /** Labor starts, and the water breaks, only while you're up. */
  restingHolds?: boolean;
  /** Eggs hatch this many real hours after they're laid. */
  hatchHours?: number;
}

/** Labor in progress (kept after the birth). Mirrors pregsys-core/src/labor.rs. */
export interface Labor {
  phase: "early" | "active" | "pushing";
  startedMs: number;
  elapsedMs: number;
  waterFirst: boolean;
  waterBrokeMs: number | null;
  paused: boolean;
  partnerAtBirth: boolean;
  /** What started it (pregsys-core/src/labor.rs Cause). */
  cause?: "unknown" | "due" | "induced" | "up" | "walking" | "wooHoo" | "you";
  /** Laying eggs: no water breaking, early labor then laying ("pushing"). */
  eggs?: boolean;
}

export interface Settings {
  syncScope: SyncScope;
  syncWaitMs: number;
  userSpecies: string;
  hybridChance: number;
  spoilerMode: SpoilerMode;
  theme: Theme;
  startWithSteamvr: boolean;
  startWithOs: boolean;
  startInTray: boolean;
  exitWithSteamvr: boolean;
  /** "Resting holds off labor" reads SteamVR's tracking (off: VRChat's values only). */
  vrPosture?: boolean;
  /** Notifications in your headset. */
  vrNotices?: VrNotices;
  /** SteamVR learns your normal height as you play (off: only the one you set). */
  vrHeightAuto?: boolean;
  /** Avatars you wear are added to the list on their own. */
  autoAddAvatars: boolean;
  /** Closing the window keeps the app running in the tray. */
  closeToTray: boolean;
  heartbeatSound: boolean;
  soundVolume: number;
  revealPulse: boolean;
  kickEvents: boolean;
  notifications: boolean;
  defaultMode: DurationMode;
  defaultSpeed: number;
  defaultCustomMs: number | null;
  settleMinutes: number;
  hideBelly: boolean;
  bellyScale: number;
  fetalSounds: boolean | null;
  osc: OscSettings;
  chatbox: ChatboxSettings;
  logDir: string | null;
  readLogs: boolean;
  showPictures: boolean;
  /** Privacy mode: names become "Hidden #123", pictures are blurred. */
  privacyMode: boolean;
  /** Privacy mode still shows your own name and picture. */
  privacyShowMe: boolean;
  /** Privacy mode turns on by itself while a streaming or recording app runs. */
  privacyWhenRecording: boolean;
  fertility: boolean;
  fertilityPeak: number;
  /** Minutes from a WooHoo until you find out (null = match the pregnancy length). */
  graceMinutes?: number | null;
  cycleAnchorMs: number | null;
  /** Fertile at set hours every day instead of the cycle (null = the cycle). */
  fertileHours?: FertileHours | null;
  multiples: Multiples;
  /** Litter mode, used instead of `multiples` when set. */
  litter?: Litter | null;
  biggerForMultiples: boolean;
  growWhenOverdue: boolean;
  genderMode: GenderMode;
  debug: boolean;
  kicks: boolean;
  kickFrequency: KickFrequency;
  allowedKicks: { weak: boolean; strong: boolean; extreme: boolean };
  kicksWithPartner: boolean;
  /** Each baby has its own personality and busy or quiet spells. */
  kickMoods: boolean;
  /** How the Movement chart draws kicks (picked on the chart). */
  kickChart?: KickChartStyle;
  /** A WooHoo while pregnant (given or received) wakes the baby up. */
  woohooWakes: boolean;
  labor: LaborSettings;
  /** Feel it. */
  haptics: HapticSettings;
  safety?: SafetySettings;
  /** `plugs`: your own plug inside someone counts as a WooHoo too. */
  sps: { enabled: boolean; types: Record<HoleType, boolean>; depth: number; seconds: number; gapSeconds: number; plugs?: boolean; plugTypes?: Record<PlugType, boolean> };
  /** Old saves only: pins, turned into `AppData.myPartners` on load (pins_to_partners in actions.rs). */
  pinnedPartners?: string[];
  /** Only WooHoos with one of your partners (`AppData.myPartners`) count. */
  partnersOnly?: boolean;
  onboarded: boolean;
  /** When you started using the app (the feedback popup waits a week). */
  firstUsedMs: number | null;
  /** When the feedback popup was last shown (it comes back every 3 months). */
  feedbackAskedMs: number | null;
  /** "Never ask again" in the feedback popup. */
  feedbackNever: boolean;
  /** The app version whose What's new pop-up was shown (it shows once after each update). */
  seenVersion?: string | null;
  betaUpdates?: boolean;
}

export interface Person {
  name: string;
  userId: string | null;
  avatarName: string | null;
  lastSeenMs: number;
  worldName?: string | null;
}

export interface Partner {
  status: PartnerStatus;
  name: string | null;
  userId: string | null;
  avatarName: string | null;
  species: string | null;
  speciesSource: SpeciesSource;
  candidates: Person[];
}

export interface SpeciesBlend {
  parts: Record<string, number>;
}

export interface Baby {
  index: number;
  name: string | null;
  mode: BabyMode;
  manualSpecies: SpeciesBlend | null;
  locks: Record<string, string>;
  reroll: number;
}

export interface Pregnancy {
  id: string;
  name: string;
  createdMs: number;
  timeline: Timeline;
  babyCount: number;
  /** Rolled in litter mode: the usual litter size then. */
  litter?: number | null;
  kind: BodyKind;
  motherSpecies: string;
  partner: Partner;
  babies: Baby[];
  reveals: Record<string, number>;
  source: PregnancySource;
  avatarId: string | null;
  worldName: string | null;
  endedMs: number | null;
  born: boolean;
  conceivedMs: number | null;
  genders: string[];
  /** partnerHere and world: for journal moments (pregsys-core/src/moments.rs). */
  kicks: { timeMs: number; strength: KickStrength; partnerHere?: boolean; world?: string | null; debug?: boolean }[];
  /** When a WooHoo woke the baby up (busier for 15 minutes after; the Movement chart shows it). */
  wakes?: { timeMs: number; debug?: boolean }[];
  /** When you wore it (its avatar or one in its group), oldest first. */
  worn?: { fromMs: number; toMs: number }[];
  /** The baby's personality, if picked by hand (null: from the ID, `kickMood()` in kickMood.ts). */
  kickMood?: KickMood | null;
  milestones: string[];
  oscHints: { speciesIndex: number | null };
  labor?: Labor | null;
  /** Eggs (kind "egg"): when the laid eggs hatch, and when they did. */
  hatchMs?: number | null;
  hatchedMs?: number | null;
  /** Debug: made or changed by the debug tools (left out of achievements). */
  debug?: boolean;
}

export interface AvatarProfile {
  id: string;
  name: string | null;
  autoName?: boolean;
  species: string | null;
  kind: BodyKind | null;
  /** How many babies on this avatar (both null: Settings; `litter` wins). */
  multiples?: Multiples | null;
  litter?: Litter | null;
  hideBelly: boolean | null;
  bellyScale: number | null;
  fetalSounds: boolean | null;
  pregnancyId: string | null;
  followGlobal: boolean;
  /** The group it's in (avatars in a group share one pregnancy). */
  groupId: string | null;
  paramNames: Record<string, string>;
  sps: { custom: boolean; sockets: string[]; types: Record<string, HoleType>; plugTypes?: Record<string, PlugType> };
  lastSeenMs: number;
  params: string[];
}

export interface JournalEntry {
  id: string;
  timeMs: number;
  pregnancyId: string | null;
  kind: "note" | "milestone" | "reveal" | "event" | string;
  title: string;
  text: string;
  image: string | null;
}

export interface Keepsake {
  id: string;
  pregnancyId: string;
  babyIndex: number;
  traitKey: string;
  value: string;
  week: number;
  timeMs: number;
}

export interface InstanceTracker {
  local: Person | null;
  worldId: string | null;
  worldName: string | null;
  instance: string | null;
  joinedMs: number | null;
  present: Person[];
  history: Person[];
}

export interface PendingConception {
  timeMs: number;
  revealMs: number;
  chance: number;
  cycleDay: number;
  /** Secret until the reveal: the UI never shows it. */
  positive: boolean;
  babyCount: number;
  litter?: number | null;
  partner: Partner;
  avatarId: string | null;
  worldName: string | null;
  /** Every WooHoo in this wait, by its time (for the history). */
  funTimes?: number[];
  /** Secret until the reveal: a later WooHoo took, when the first didn't. */
  later?: { timeMs: number; partner: Partner; worldName: string | null } | null;
  /** Debug: a debug tool changed this wait. */
  debug?: boolean;
}

export interface RevealResult {
  timeMs: number;
  eventMs: number;
  positive: boolean;
  seen: boolean;
}

export interface FunEvent {
  timeMs: number;
  partnerName: string | null;
  partnerUserId: string | null;
  avatarId: string | null;
  worldName: string | null;
  /** It led to a pregnancy (null = not known yet, or from before this was saved). */
  took?: boolean | null;
  /** The wait it was part of (its first WooHoo's time), saved at the reveal. */
  waitMs?: number | null;
  /** Debug: test buddies in the instance then. A WooHoo with nobody named goes when they do. */
  testBuddiesHere?: string[];
  /** While already pregnant: not a try, so never part of a wait or a result. */
  alreadyPregnant?: boolean;
  /** "Only my partners" was on and it wasn't with one: not a try either. */
  notPartner?: boolean;
  /** "We used protection" while waiting: the wait was called off, so not a try either. */
  protected?: boolean;
  /** Debug: a debug WooHoo, or helped by a debug tool (left out of achievements). */
  debug?: boolean;
}

/** Someone you added to your partners (💞 on the Partners tab). */
/** A pregnancy that's gone (stopped or deleted): only what flattens a belly VRChat kept. */
export interface Stop {
  id: string;
  avatarId: string | null;
  endedMs: number;
}

export interface MyPartner {
  name: string;
  userId: string | null;
  addedMs: number;
}

export interface AvatarGroup {
  id: string;
  name: string;
  pregnancyId: string | null;
}

export interface AppData {
  version: number;
  settings: Settings;
  pregnancies: Pregnancy[];
  activePregnancyId: string | null;
  avatars: Record<string, AvatarProfile>;
  groups: Record<string, AvatarGroup>;
  speciesAnswers: Record<string, string>;
  communitySpecies: Record<string, string>;
  journal: JournalEntry[];
  keepsakes: Keepsake[];
  instance: InstanceTracker;
  currentAvatarId: string | null;
  waiting: PendingConception[];
  lastReveal: RevealResult | null;
  funLog: FunEvent[];
  /** Your partners, added by hand (see `Settings.partnersOnly`). */
  myPartners?: MyPartner[];
  stops?: Stop[];
  syncValues: Record<string, number>;
  achievements: Record<string, number>;
  /** Debug: only earned with what the debug tools made. Marked on Me, left out of the count and Share. */
  testAchievements?: string[];
  /** Debug: when Test Buddy was added (null = not there). */
  testBuddySince?: number | null;
  /** Debug: the test buddies that are on, by user ID. */
  testBuddies?: string[];
  /** Your standing headset height above the floor, learned from SteamVR. */
  vrStandingM?: number | null;
}

/** A newer version on GitHub, ready to install. */
export interface UpdateInfo {
  version: string;
  notes: string | null;
  /** A beta (a pre-release on GitHub). */
  beta: boolean;
}

/** An update check: the update, and whether the beta channel ended (no beta newer than the latest release). */
export interface UpdateCheck {
  update: UpdateInfo | null;
  betaOver: boolean;
}

export interface Status {
  vrchatRunning: boolean;
  /** This (or the last) VRChat run: when it started and when it closed (null while it runs). */
  vrchatSinceMs?: number | null;
  vrchatUntilMs?: number | null;
  /** Earlier VRChat runs, oldest first (untilMs null: the app closed first). */
  vrchatRuns?: VrchatRun[];
  steamvrRunning: boolean;
  /** Feel it: OGB's OSC port, when it's running. */
  ogbPort?: number | null;
  /** Feel it: SteamVR can buzz the controllers. */
  vrBuzzReady?: boolean;
  /** Feel it: PiShock's details are filled in; shocks armed for this run; what PiShock last said. */
  pishockReady?: boolean;
  pishockArmed?: boolean;
  pishockLast?: string | null;
  /** XSOverlay is running, and OVR Toolkit's notification API answers. */
  xsoverlayRunning?: boolean;
  ovrToolkitRunning?: boolean;
  /** A streaming or recording app that's running (its name). */
  recordingApp?: string | null;
  oscActive: boolean;
  oscquery: boolean;
  vrchatFound: boolean;
  sendTarget: string | null;
  recvPort: number | null;
  backupPort: number | null;
  queryPort: number | null;
  vrchatQuery: string | null;
  lastHeardMs: number | null;
  avatarId: string | null;
  avatarParams: string[] | null;
  /** Switching avatars: the new one is still loading. */
  avatarLoading: boolean;
  /** The Hide Belly Sync parameter's name (it can be renamed). */
  hideBelly: string | null;
  lastStage: number | null;
  lastExtra: number | null;
  logDir: string | null;
  logFile: string | null;
  worldName: string | null;
  others: Person[];
  note: string | null;
  trayAvailable: boolean;
  spsFound: string[];
  spsLive: { name: string; channel: string; value: number; holeType: HoleType; counts: boolean }[];
  spsProgress: number;
  /** Your SPS plugs, how far inside someone (0 to 1). */
  spsPlugs?: { name: string; value: number; plugType: PlugType; counts: boolean }[];
  /** A WooHoo that didn't start labor, and why (until another one can count). */
  woohooNote?: string | null;
  /** A WooHoo woke the baby up: busy until then. */
  awakeUntilMs?: number | null;
  /** VRChat says you're AFK (labor waits). */
  afk?: boolean;
  /** Standing up (not seated or lying down). */
  up?: boolean;
  /** VRChat's Upright value (debug). */
  upright?: number | null;
  /** Where "up or resting" comes from. */
  postureSource?: "steamvr" | "vrchat";
  /** SteamVR: headset below its highest (m), and lying down by the hip tracker. */
  vrDropM?: number | null;
  vrLying?: boolean | null;
  /** SteamVR: lying down by the headset's tilt, and your saved standing height (m). */
  vrTilted?: boolean | null;
  vrStandingM?: number | null;
  /** SteamVR: your normal height is proven this session (held 20 s in total). */
  vrProven?: boolean;
  /** SteamVR says resting (by height) while your avatar stands: the saved height may be off. */
  vrHeightDoubt?: boolean;
  /** SteamVR: full-body trackers, whether one is set as your waist, and whether it's tracked now. */
  vrTrackers?: number;
  vrWaist?: boolean;
  vrHipTracked?: boolean;
  /** The worn avatar can show labor. */
  laborSupported: boolean;
  /** Another avatar sharing this pregnancy that can show labor. */
  laborAvatar: string | null;
  /** The partner is in the instance (null = can't tell). */
  partnerHere: boolean | null;
  /** Labor time so far (live, for the progress bar). */
  laborElapsedMs?: number | null;
  /** Labor is waiting right now (live). */
  laborPaused?: boolean | null;
  /** The instance you're in, from the log (null = not in a world, or no log). */
  instanceKind?: InstanceKind | null;
  /** Settings > Safety hides the belly in this instance. */
  autoHidden?: boolean;
  /** You showed the belly in this instance ("Show here"). */
  shownHere?: boolean;
  /** VRChat's Safe Mode is on and Settings > Safety hides the belly for it. */
  safeMode?: boolean;
  /** Settings > Safety: labor waits in this instance. */
  laborHeld?: boolean;
  mappingPath: string;
  dataDir: string;
}

export interface NewPregnancy {
  name?: string | null;
  startMs?: number | null;
  mode?: DurationMode | null;
  speed?: number | null;
  customMs?: number | null;
  babyCount?: number | null;
  litter?: number | null;
  kind?: BodyKind | null;
  motherSpecies?: string | null;
  source?: PregnancySource;
  avatarId?: string | null;
  makeCurrent?: boolean | null;
}

export interface ParamDef {
  name: string;
  type: "float" | "int" | "bool";
  synced?: boolean;
  required?: boolean;
  optional?: boolean;
  aliases?: string[];
}

export type SyncRole = "hideBelly" | "fetalSounds" | "visibility";

export interface Mapping {
  version: number;
  comment?: string;
  sendIntervalMs: number;
  minStageChange: number;
  heartbeat: { intervalMs: number; timeoutMs: number };
  overdue: { maxOverdueFraction: number };
  parameters: Record<string, ParamDef>;
  /** `role`: a built-in entry (renamable, never removed, always on/off). */
  sync: { name: string; type: "float" | "int" | "bool"; role?: SyncRole }[];
  kicks: { weak: number; strong: number; extreme: number; holdMs: number; contraction?: number };
}

export interface AvatarPreview {
  name: string | null;
  author: string | null;
  picture: string | null;
  public: boolean;
}

export interface MappingInfo {
  mapping: Mapping;
  path: string;
  syncedBits: number;
  syncedBitsAll: number;
}

/** Settings > Troubleshooting: something wrong in the save or settings (pregsys-core/src/check.rs). */
export interface Problem {
  id: string;
  text: string;
  atMs: number | null;
  /** Ways to fix it; the index is what `fixProblem` takes. */
  fixes: string[];
  /** A tab that helps. */
  go: "partners" | null;
}

export interface VrchatRun {
  sinceMs: number;
  untilMs: number | null;
}
