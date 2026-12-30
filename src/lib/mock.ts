// Browser-only stand-in for the Rust backend, so the UI can be previewed
// with `npm run dev` in any browser. Data lives in localStorage.

import type { AppData, AvatarProfile, InstanceKind, JournalEntry, Keepsake, KickMood, Mapping, MappingInfo, NewPregnancy, Partner, Person, Pregnancy, Problem, ResetKind, Settings, Status } from "./types";
import { emptyData, baby, defaultSettings } from "./testdata";
import { newTimeline, progress } from "./timeline";
import { chance, cycleMs, dayNow, graceMs, isEggs, isIncubating, MAX_BABIES, rollLitter } from "./fertility";
import { groupMembers, isMyPartner, owner, pendingFor, pregnancyFor, pregnancyIdOf, samePartner } from "./scope";
import { socketCounts, typeOf } from "./sps";
import { FIXED, PARAM_BITS } from "./params";
import { TEST_BUDDIES, isTestBuddy } from "./testbuddy";

const KEY = "pregsys-mock-data";
// PiShock's details in the preview (memory only, like the app keeps them out of the save).
type MockShocker = { key: string; link: string; target: string; name: string; role: { on: boolean; kicks: boolean; contractions: boolean; moments: boolean; shocks: boolean } };
let mockPi = { username: "", apikey: "", openshockToken: "", openshockServer: "", shockers: [] as MockShocker[] };
const mockPiReady = () => {
  const link = data.settings.haptics?.pishock?.link ?? "piShockWeb";
  const login = link === "piShockWeb" ? !!(mockPi.username && mockPi.apikey) : link === "openShock" ? !!mockPi.openshockToken : true;
  return login && mockPi.shockers.some((x) => x.link === link && x.role.on);
};
let mockPiArmed = false;
let mockLastTestShock = 0;
type Listener = (payload: unknown) => void;
const listeners = new Map<string, Set<Listener>>();

function emit(event: string, payload: unknown = null) {
  listeners.get(event)?.forEach((l) => l(payload));
}

export function mockListen(event: string, cb: Listener): () => void {
  if (!listeners.has(event)) listeners.set(event, new Set());
  listeners.get(event)!.add(cb);
  return () => listeners.get(event)?.delete(cb);
}

let idn = 0;
const newId = (p: string) => `${p}_${Date.now().toString(16)}${(idn++).toString(16)}`;

const DEMO_PEOPLE: Person[] = [
  { name: "Ember Fox", userId: "usr_00000000-0000-0000-0000-000000000001", avatarName: "Kitsune Deluxe", lastSeenMs: Date.now() - 60_000, worldName: "Cozy Cabin" },
  { name: "Rex", userId: "usr_00000000-0000-0000-0000-000000000002", avatarName: "Wolf Pup v2", lastSeenMs: Date.now() - 3_600_000, worldName: "Cozy Cabin" },
  { name: "Scales", userId: "usr_00000000-0000-0000-0000-000000000003", avatarName: "Dragon Kin", lastSeenMs: Date.now() - 7_200_000, worldName: "Cozy Cabin" },
];

const prof = (id: string, name: string): AvatarProfile => ({
  id, name, species: null, kind: null, hideBelly: null, bellyScale: null, fetalSounds: null, pregnancyId: null,
  followGlobal: false, lastSeenMs: Date.now(), params: ["Pregnancy/Stage", "Pregnancy/HideBelly", "Pregnancy/AppActive", "OGB/Orf/Pussy/PenOthersNewRoot", "OGB/Orf/Mouth/PenOthersNewRoot", "OGB/Socket/Hole1/DepthOthers", "OGB/Socket/Hole1/DepthOthers_PointSeparation", "OGB/Socket/Hole1/DepthRadius", "OGB/Version/11"], groupId: null, paramNames: {},
  sps: { custom: false, sockets: [], types: {} },
});

/** Like storage.rs load: what was wrong with the save, once. */
let loadWarning: string | null = null;

function load(): AppData {
  try {
    const raw = localStorage.getItem(KEY);
    if (raw) {
      // Like the app: settings saved by an older version get the new ones filled in.
      const saved = JSON.parse(raw);
      const def = defaultSettings();
      // Saves from when there was one Test Buddy.
      if (saved.testBuddySince && !saved.testBuddies?.length) saved.testBuddies = [TEST_BUDDIES[0].id];
      // Settings that can't be read are reset; everything else stays (storage.rs parse_keeping_data).
      if (saved.settings != null && (typeof saved.settings !== "object" || Array.isArray(saved.settings))) {
        delete saved.settings;
        loadWarning = "Your settings couldn't be read, so they were reset to the defaults. Everything else (pregnancies, WooHoos, partners, achievements) is fine. A copy of the old file was kept.";
      }
      return { ...emptyData(), ...saved, groups: saved.groups ?? {}, settings: {
          ...def,
          ...saved.settings,
          sps: { ...def.sps, ...saved.settings?.sps },
          haptics: { ...def.haptics, ...saved.settings?.haptics, pishock: { ...def.haptics.pishock, ...saved.settings?.haptics?.pishock } },
        },
      };
    }
  } catch {
    /* fall through to fresh data */
  }
  const d = emptyData();
  d.instance = {
    local: { name: "You", userId: "usr_demo_me", avatarName: "Bunny Base", lastSeenMs: Date.now() },
    worldId: "wrld_demo",
    worldName: "Cozy Cabin",
    instance: "1~private(usr_demo_me)",
    joinedMs: Date.now() - 3_600_000,
    present: [{ name: "You", userId: "usr_demo_me", avatarName: "Bunny Base", lastSeenMs: Date.now() }, ...DEMO_PEOPLE],
    history: DEMO_PEOPLE,
  };
  const old = (id: string, name: string, days: number, params?: string[]) => ({ ...prof(id, name), lastSeenMs: Date.now() - days * 86_400_000, ...(params ? { params } : {}) });
  d.avatars = {
    avtr_bunny: prof("avtr_bunny", "Bunny Base"),
    avtr_fox: prof("avtr_fox", "Kitsune Girl"),
    avtr_human: prof("avtr_human", "Manuka"),
    avtr_old1: old("avtr_old1", "Summer Bunny", 40),
    avtr_old2: old("avtr_old2", "Witchy Rusk", 75),
    avtr_plain1: old("avtr_plain1", "Avali Default", 1, ["VelocityX", "Grounded"]),
    avtr_plain2: old("avtr_plain2", "Robot Test", 3, ["VelocityX"]),
  };
  d.currentAvatarId = "avtr_bunny";
  d.settings.cycleAnchorMs = Date.now() - (cycleMs(d.settings) * 8) / 28;
  return d;
}

let data: AppData = load();
const save = () => {
  try {
    localStorage.setItem(KEY, JSON.stringify(data));
  } catch {
    /* storage may be blocked; keep in memory */
  }
};
const changed = () => {
  save();
  emit("data-changed");
};

/** VRChat's instance type from the part after `wrld_…:` (same as safety.rs). */
function instanceKind(i: string | null): InstanceKind | null {
  if (!i?.trim()) return null;
  const has = (t: string) => i.includes(`~${t}`);
  if (has("private(")) return has("canRequestInvite") ? "invitePlus" : "invite";
  if (has("friends(")) return "friends";
  if (has("hidden(")) return "friendsPlus";
  if (has("group(")) return has("groupAccessType(public)") ? "groupPublic" : has("groupAccessType(plus)") ? "groupPlus" : "group";
  return "public";
}

/** "Show here": the instance where you showed the belly. */
let shownHere: string | null = null;

// The preview's VRChat "started" 2.5 hours before the page loaded.
const mockVrchatSince = Date.now() - 2.5 * 3_600_000;

function status(): Status {
  const p = pregnancyFor(data, data.currentAvatarId);
  const here = data.settings.readLogs ? data.instance.instance : null;
  if (shownHere !== here) shownHere = null;
  const kind = instanceKind(here);
  const safety = data.settings.safety;
  return {
    vrchatRunning: !beforeUnity,
    unity: !!beforeUnity,
    vrchatSinceMs: mockVrchatSince,
    vrchatUntilMs: null,
    vrchatRuns: [{ sinceMs: mockVrchatSince - 26 * 3_600_000, untilMs: mockVrchatSince - 22 * 3_600_000 }],
    steamvrRunning: false,
    ogbPort: 33776,
    vrBuzzReady: false,
    pishockReady: mockPiReady(),
    pishockArmed: mockPiArmed,
    pishockLast: null,
    xsoverlayRunning: false,
    ovrToolkitRunning: false,
    recordingApp: null,
    oscActive: true,
    oscquery: true,
    vrchatFound: true,
    sendTarget: "127.0.0.1:9000 (preview)",
    recvPort: 52011,
    backupPort: 9001,
    queryPort: 52012,
    vrchatQuery: "127.0.0.1:52100 (preview)",
    lastHeardMs: Date.now() - 3000,
    avatarId: data.currentAvatarId,
    avatarParams: data.currentAvatarId ? data.avatars[data.currentAvatarId]?.params ?? null : null,
    avatarLoading: false,
    hideBelly: mapping ? (mapping.sync.find((s) => s.role === "hideBelly")?.name ?? null) : "Pregnancy/HideBelly",
    lastStage: p ? Math.min(1, progress(p.timeline, Date.now())) : pendingFor(data, data.currentAvatarId) ? 0 : null,
    lastExtra: p ? (data.settings.biggerForMultiples ? extraFor(p.babyCount, p.litter ?? null) : 0) : null,
    logDir: "(browser preview)",
    logFile: null,
    worldName: data.instance.worldName,
    others: data.instance.present.filter((x) => x.userId !== data.instance.local?.userId),
    note: "Browser preview: no real OSC or log reading.",
    trayAvailable: false,
    spsFound: ["Hole1", "Mouth", "Pussy"],
    spsLive: ["Hole1", "Mouth", "Pussy"].map((name) => {
      const a = data.currentAvatarId ? data.avatars[data.currentAvatarId] : undefined;
      return { name, channel: "PenOthersNewRoot", value: 0, holeType: typeOf(a, name), counts: socketCounts(data.settings, a, name) };
    }),
    spsProgress: 0,
    awakeUntilMs: awakeUntil > Date.now() ? awakeUntil : null,
    woohooNote: woohooNote && Date.now() - woohooNote.at < data.settings.sps.gapSeconds * 1000 ? woohooNote.text : null,
    up: true,
    upright: null,
    postureSource: "vrchat",
    vrDropM: null,
    vrLying: null,
    vrTilted: null,
    vrStandingM: data.vrStandingM ?? null,
    vrProven: false,
    vrHeightDoubt: false,
    vrTrackers: 0,
    vrWaist: false,
    vrHipTracked: false,
    laborSupported: true,
    laborAvatar: null,
    partnerHere: p && p.partner.name ? data.instance.present.some((x) => x.name === p.partner.name) : null,
    // The preview's labor just runs on the clock.
    laborPaused: p?.labor ? p.labor.paused : null,
    instanceKind: kind,
    autoHidden: !!kind && !!safety?.hideBellyIn.includes(kind) && shownHere == null,
    shownHere: shownHere != null,
    // The preview reads no log, so VRChat's Safe Mode is never on.
    safeMode: false,
    laborHeld: !!kind && !!safety?.laborWaitsIn.includes(kind),
    laborElapsedMs: p?.labor ? Math.min(Date.now() - p.labor.startedMs + p.labor.elapsedMs, data.settings.labor.minutes * 60_000) : null,
    mappingPath: "config/osc-parameters.json",
    dataDir: "(localStorage)",
  };
}

const unknownPartner = (candidates: Person[]): Partner => ({ status: "unknown", name: null, userId: null, avatarName: null, species: null, speciesSource: "fallback", candidates });

function guessPartner(): Partner {
  const others = data.instance.present.filter((x) => x.userId !== data.instance.local?.userId);
  const p = others.length === 1 ? others[0] : null;
  return p
    ? { status: "guessed", name: p.name, userId: p.userId, avatarName: p.avatarName, species: null, speciesSource: "guess", candidates: [...others] }
    : unknownPartner([...others]);
}

const partnerOf = (p: Person, status: Partner["status"], candidates: Person[]): Partner => ({ status, name: p.name, userId: p.userId, avatarName: p.avatarName, species: null, speciesSource: "guess", candidates });

/** Who it was: someone from the list, a typed name, or at random. */
function chosenPartner(candidates: Person[], person: Person | null, name: string | null, random?: boolean): Partner {
  const r = random && candidates.length ? candidates[Math.floor(Math.random() * candidates.length)] : null;
  if (r) return partnerOf(r, "random", candidates);
  if (person) return partnerOf(person, "confirmed", candidates);
  if (name?.trim()) return { status: "manual", name: name.trim(), userId: null, avatarName: null, species: null, speciesSource: "fallback", candidates };
  return unknownPartner(candidates);
}

/** The guess, or at random once you've WooHoo'd here as many times as there are other people (2+). */
function funPartner(now: number): Partner {
  const partner = guessPartner();
  const here = partner.candidates.length;
  const joined = data.instance.joinedMs ?? now;
  const woohoos = 1 + data.funLog.filter((f) => f.timeMs >= joined).length;
  return !partner.name && here >= 2 && woohoos >= here ? chosenPartner(partner.candidates, null, null, true) : partner;
}

/** The settings checks and the simple save ones from check.rs (the WooHoo/try links are only checked in the app). */
function mockProblems(): { problem: Problem; fns: (() => void)[] }[] {
  const out: { problem: Problem; fns: (() => void)[] }[] = [];
  const add = (id: string, text: string, fixes: [string, () => void][], go: Problem["go"] = null) =>
    out.push({ problem: { id, text, atMs: null, fixes: fixes.map((f) => f[0]), go }, fns: fixes.map((f) => f[1]) });
  const s = data.settings;
  if (s.partnersOnly && !data.myPartners?.length)
    add("partners-none", "Only my partners is on, but you have no partners, so no WooHoo can start a pregnancy.", [["Turn off Only my partners", () => (s.partnersOnly = false)]], "partners");
  if (s.partnersOnly && !s.readLogs)
    add("partners-logs", "Only my partners needs log reading to know who it was. With it off, no WooHoo counts.", [
      ["Turn on log reading", () => (s.readLogs = true)],
      ["Turn off Only my partners", () => (s.partnersOnly = false)],
    ]);
  const ids = new Set(data.pregnancies.map((p) => p.id));
  const j = data.journal.filter((e) => e.pregnancyId && !ids.has(e.pregnancyId)).length;
  if (j) add("journal", `${j} journal entr${j > 1 ? "ies are" : "y is"} for a pregnancy that's gone.`, [["Remove them", () => (data.journal = data.journal.filter((e) => !e.pregnancyId || ids.has(e.pregnancyId)))]]);
  for (const p of data.pregnancies.filter((p) => p.born && p.endedMs == null))
    add(`born:${p.id}`, `“${p.name}” is marked born but never ended.`, [["Not born yet", () => (p.born = false)]]);
  return out;
}

/** "Only my partners": the partner narrowed to yours, or null when it can't count (only_partners in actions.rs). */
function onlyPartners(partner: Partner): Partner | null {
  if (isMyPartner(data, partner.name, partner.userId)) return partner;
  if (partner.name && partner.status !== "random") return null;
  const mine = partner.candidates.filter((c) => isMyPartner(data, c.name, c.userId));
  if (!mine.length) return null;
  if (mine.length === 1) return partnerOf(mine[0], "guessed", partner.candidates);
  if (partner.status === "random") return partnerOf(mine[Math.floor(Math.random() * mine.length)], "random", partner.candidates);
  return unknownPartner(partner.candidates);
}

function creditFun(timeMs: number, partner: Partner) {
  const f = data.funLog.find((x) => x.timeMs === timeMs);
  if (f) Object.assign(f, { partnerName: partner.name, partnerUserId: partner.userId });
}

/** Extra size for twins and more: litters off by count (up to quads), litters on by how many over the usual size (stage.rs SINGLES / LITTERS). */
function extraFor(babies: number, litter: number | null): number {
  const n = Math.min(babies, MAX_BABIES);
  if (litter == null) return [0, 0.35, 0.6, 0.8][Math.min(4, Math.max(1, n)) - 1];
  return [0, 0.15, 0.3, 0.45, 0.6, 0.7, 0.8, 0.9][Math.min(7, Math.max(0, n - litter))];
}

/** How many babies, and the usual litter size in litter mode (fertility.rs roll_count, model.rs baby_odds). */
function rollBabies(avatarId: string | null): { babyCount: number; litter: number | null } {
  const r = Math.random();
  const prof = avatarId ? data.avatars[avatarId] : undefined;
  const litter = prof?.litter ?? (prof?.multiples ? null : data.settings.litter) ?? null;
  if (litter) return { babyCount: rollLitter(litter, r), litter: Math.min(MAX_BABIES, Math.max(1, litter.usual)) };
  const m = prof?.multiples ?? data.settings.multiples;
  const [q, t, w] = m === "realistic" ? [0, 0.001, 0.031] : m === "lots" ? [0.02, 0.1, 0.35] : [0.002, 0.022, 0.122];
  return { babyCount: r < q ? 4 : r < t ? 3 : r < w ? 2 : 1, litter: null };
}

function setCurrent(avatarId: string | null, id: string | null) {
  if (data.settings.syncScope === "perAvatar" && avatarId) {
    const o = owner(data, avatarId) ?? avatarId;
    if (data.groups[o]) {
      data.groups[o].pregnancyId = id;
      return;
    }
    const p = (data.avatars[o] ??= prof(o, "Unnamed avatar"));
    if (p.followGlobal) data.activePregnancyId = id;
    else p.pregnancyId = id;
  } else data.activePregnancyId = id;
}

/** Laid: eggs hatch later (actions.rs give_birth). */
function markBorn(p: Pregnancy, now: number) {
  p.born = true;
  if (isEggs(p)) p.hatchMs = now + (data.settings.labor.hatchHours ?? 72) * 3_600_000;
}

/** Eggs whose time came hatch, at their time (actions.rs take_hatched). */
function hatchDue(now: number) {
  let any = false;
  for (const p of data.pregnancies.filter(isIncubating)) {
    // Laid before eggs had a hatch time (older saves): they hatched when laid.
    const at = p.hatchMs ?? p.endedMs ?? now;
    if (now >= at) {
      p.hatchedMs = at;
      any = true;
    }
  }
  if (any) changed();
}

/** A new labor for this pregnancy (labor.rs Labor::for_pregnancy). */
function newLabor(p: Pregnancy, now: number, cause: NonNullable<Pregnancy["labor"]>["cause"]): NonNullable<Pregnancy["labor"]> {
  return { phase: "early", startedMs: now, elapsedMs: 0, waterFirst: false, waterBrokeMs: null, paused: false, partnerAtBirth: false, cause, eggs: isEggs(p) };
}

/** model.rs `Pregnancy::note_worn`: worn right now (joins a stretch seen within 30 s). */
/** model.rs `note_worn`: true when a new stretch starts (after a gap). */
function noteWorn(p: Pregnancy, now: number): boolean {
  const last = (p.worn ??= []).at(-1);
  if (last && now >= last.toMs && now - last.toMs <= 30_000) {
    last.toMs = now;
    return false;
  }
  p.worn.push({ fromMs: now, toMs: now });
  return true;
}

function createPregnancy(opts: NewPregnancy & { partner?: Partner; babyCount?: number | null }): Pregnancy {
  const now = Date.now();
  const s = data.settings;
  const aid = opts.avatarId ?? data.currentAvatarId;
  const rolled = opts.babyCount != null ? { babyCount: opts.babyCount, litter: opts.litter ?? null } : rollBabies(aid);
  const p: Pregnancy = {
    id: newId("preg"),
    name: opts.name?.trim() || `Little Bean #${data.pregnancies.length + 1}`,
    createdMs: now,
    timeline: newTimeline(opts.startMs ?? now, opts.mode ?? s.defaultMode, opts.speed ?? s.defaultSpeed, opts.customMs ?? s.defaultCustomMs),
    babyCount: rolled.babyCount,
    litter: rolled.litter,
    // The avatar's Eggs switch (actions.rs start_pregnancy: kind from the profile).
    kind: (aid && data.avatars[aid]?.kind) || "human",
    motherSpecies: s.userSpecies,
    partner: opts.partner ?? guessPartner(),
    babies: [],
    reveals: {},
    source: opts.source ?? "manual",
    avatarId: aid,
    worldName: data.instance.worldName,
    endedMs: null,
    born: false,
    conceivedMs: opts.source === "conception" ? (opts.startMs ?? now) : null,
    genders: [],
    kicks: [],
    // engine.rs `note_worn`: worn from the start (the preview is always "wearing" it).
    worn: [{ fromMs: now, toMs: now }],
    milestones: [],
    oscHints: { speciesIndex: null },
  };
  p.babies = Array.from({ length: p.babyCount }, (_, i) => baby(i));
  p.genders = Array.from({ length: p.babyCount }, () => (Math.random() < 0.5 ? "girl" : "boy"));
  data.pregnancies.push(p);
  setCurrent(aid, p.id);
  return p;
}

function resolveDue() {
  const now = Date.now();
  const i = data.waiting.findIndex((w) => w.revealMs <= now);
  if (i < 0) return;
  const w = data.waiting.splice(i, 1)[0];
  const later = w.later;
  const tookMs = later?.timeMs ?? w.timeMs;
  const partner = later && !((later.partner.name == null || later.partner.status === "random") && w.partner.name != null && later.worldName === w.worldName) ? later.partner : w.partner;
  const first = Math.min(w.timeMs, ...(w.funTimes ?? []));
  for (const f of data.funLog) {
    if (f.timeMs === tookMs || w.funTimes?.includes(f.timeMs)) {
      f.took = w.positive && f.timeMs === tookMs;
      f.waitMs = first;
      if (f.took) Object.assign(f, { partnerName: partner.name, partnerUserId: partner.userId });
    }
  }
  if (w.positive) createPregnancy({ startMs: tookMs, source: "conception", avatarId: w.avatarId, partner, babyCount: w.babyCount, litter: w.litter ?? null });
  data.lastReveal = { timeMs: now, eventMs: tookMs, positive: w.positive, seen: false };
  changed();
  emit("reveal", w.positive);
}

setInterval(() => {
  resolveDue();
  emit("status", status());
}, 1000);

function closePregnancy(id: string) {
  const p = data.pregnancies.find((x) => x.id === id);
  if (p) p.endedMs = Date.now();
  // "You're pregnant!" was about this one: same rule as end_pregnancy in actions.rs.
  const r = data.lastReveal;
  if (p && r?.positive && p.source === "conception" && p.timeline.startMs === r.eventMs) r.seen = true;
  if (data.activePregnancyId === id) data.activePregnancyId = null;
  Object.values(data.avatars).forEach((a) => a.pregnancyId === id && (a.pregnancyId = null));
  Object.values(data.groups).forEach((g) => g.pregnancyId === id && (g.pregnancyId = null));
}

/** Stopping or deleting: gone as if it never happened (end_pregnancy in actions.rs; the mock has no achievement rules to lock again). */
function removePregnancy(id: string) {
  const p = data.pregnancies.find((x) => x.id === id);
  if (!p) return;
  const now = Date.now();
  const during = (f: { timeMs: number }, q: Pregnancy) => f.timeMs >= q.timeline.startMs && f.timeMs <= (q.endedMs ?? now);
  const was = data.funLog.filter((f) => f.alreadyPregnant && during(f, p)).map((f) => f.timeMs);
  closePregnancy(id);
  const r = data.lastReveal;
  if (r?.positive && p.source === "conception" && p.timeline.startMs === r.eventMs) data.lastReveal = null;
  data.pregnancies = data.pregnancies.filter((x) => x.id !== id);
  data.journal = data.journal.filter((j) => j.pregnancyId !== id);
  data.keepsakes = data.keepsakes.filter((k) => k.pregnancyId !== id);
  const t = p.conceivedMs;
  if (t != null) {
    const wait = data.funLog.find((f) => f.timeMs === t)?.waitMs ?? t;
    for (const f of data.funLog) if (f.timeMs === t || f.waitMs === wait) f.took = false;
  }
  for (const f of data.funLog) if (was.includes(f.timeMs) && !data.pregnancies.some((q) => during(f, q))) f.alreadyPregnant = false;
  data.stops = [...(data.stops ?? []), { id, avatarId: p.avatarId, endedMs: p.endedMs ?? now }].slice(-50);
}

// Groups: same rules as pregsys-core/src/actions.rs.
function hasPregnancy(ownerId: string): boolean {
  const id = pregnancyIdOf(data, ownerId);
  return data.pregnancies.some((p) => p.id === id && !p.endedMs) || data.waiting.some((w) => w.avatarId === ownerId);
}

function movePregnancy(from: string, to: string) {
  const src = data.groups[from] ?? data.avatars[from];
  const preg = src?.pregnancyId ?? null;
  if (src) src.pregnancyId = null;
  const dst = data.groups[to] ?? data.avatars[to];
  if (dst) dst.pregnancyId = preg;
  data.waiting.forEach((w) => w.avatarId === from && (w.avatarId = to));
}

function pruneGroups() {
  const used = new Set(Object.values(data.avatars).map((a) => a.groupId));
  for (const g of Object.keys(data.groups)) {
    if (used.has(g)) continue;
    delete data.groups[g];
    data.waiting = data.waiting.filter((w) => w.avatarId !== g);
  }
}

function setAvatarGroup(avatarId: string, groupId: string | null) {
  if (groupId && !data.groups[groupId]) throw new Error("That group doesn't exist anymore.");
  const p = data.avatars[avatarId];
  if (!p) throw new Error("That avatar isn't in your list.");
  const old = p.groupId && data.groups[p.groupId] ? p.groupId : null;
  if (old === groupId) return;
  const carried = old ? (groupMembers(data, old).length === 1 ? old : "") : avatarId;
  const carries = !!carried && hasPregnancy(carried);
  if (groupId && carries && hasPregnancy(groupId)) throw new Error(`${p.name ?? "This avatar"} and ${data.groups[groupId].name} both have a pregnancy. End or finish one first.`);
  p.groupId = groupId;
  if (carries) movePregnancy(carried, groupId ?? avatarId);
  pruneGroups();
}

let mapping: Mapping | null = null;


/** Debug: your data as it was before "Test in Unity". */
let beforeUnity: typeof data | null = null;
/** Everything goes back as it was before the test, except your settings. */
function stopUnity() {
  if (!beforeUnity) return;
  data = { ...beforeUnity, settings: data.settings };
  beforeUnity = null;
}

/** Debug: a test buddy (or all of them) and everything they touched go away. */
function removeTestBuddy(id?: string) {
  const mine = (userId: string | null | undefined) => (id ? userId === id : isTestBuddy(userId));
  const theirs = (p: Pregnancy) => mine(p.partner.userId) || (p.partner.name == null && p.partner.candidates.some((c) => mine(c.userId)));
  for (const p of data.pregnancies.filter(theirs)) removePregnancy(p.id);
  const gone = data.funLog.filter((f) => mine(f.partnerUserId) || (f.partnerName == null && f.testBuddiesHere?.some(mine))).map((f) => f.timeMs);
  data.funLog = data.funLog.filter((f) => !gone.includes(f.timeMs));
  data.waiting = data.waiting.filter((w) => !mine(w.partner.userId));
  for (const w of data.waiting) {
    if (w.later ? mine(w.later.partner.userId) || gone.includes(w.later.timeMs) : gone.includes(w.timeMs)) Object.assign(w, { later: null, positive: false });
    w.funTimes = (w.funTimes ?? []).filter((t) => !gone.includes(t));
    if (gone.includes(w.timeMs)) w.timeMs = w.funTimes[0] ?? w.timeMs;
  }
  data.waiting = data.waiting.filter((w) => !(gone.includes(w.timeMs) && !w.funTimes?.length));
  data.instance.present = data.instance.present.filter((x) => !mine(x.userId));
  data.instance.history = data.instance.history.filter((x) => !mine(x.userId));
  data.testBuddies = (data.testBuddies ?? []).filter((x) => !mine(x));
  if (!data.testBuddies.length) data.testBuddySince = null;
}

export const mock = {
  async get_data() {
    return structuredClone(data);
  },
  async get_status() {
    hatchDue(Date.now());
    const worn = pregnancyFor(data, data.currentAvatarId);
    // engine.rs `note_worn`: a new stretch tells the UI, so the chart shows the gap.
    if (worn && noteWorn(worn, Date.now())) changed();
    return status();
  },
  async take_load_warning() {
    const w = loadWarning;
    loadWarning = null;
    return w;
  },
  async save_settings({ settings, share }: { settings: Settings; share?: string | null }) {
    // Turning debug mode off removes Test Buddy.
    if (data.settings.debug && !settings.debug) {
      stopUnity();
      removeTestBuddy();
    }
    // A wait to find out follows a new pregnancy length (actions.rs retime_waits).
    const grace = graceMs(settings);
    if (grace !== graceMs(data.settings)) for (const w of data.waiting) w.revealMs = Math.min(w.timeMs, ...(w.funTimes ?? [])) + grace;
    const oldScope = data.settings.syncScope;
    data.settings = settings;
    scopeChanged(oldScope, share ?? null);
    changed();
    return null;
  },
  async create_pregnancy({ opts }: { opts: NewPregnancy }) {
    const p = createPregnancy(opts);
    changed();
    return structuredClone(p);
  },
  async save_pregnancy({ pregnancy }: { pregnancy: Pregnancy }) {
    const i = data.pregnancies.findIndex((p) => p.id === pregnancy.id);
    if (i < 0) throw new Error("pregnancy not found");
    data.pregnancies[i] = structuredClone(pregnancy);
    changed();
  },
  async end_pregnancy({ id }: { id: string }) {
    removePregnancy(id);
    changed();
  },
  async give_birth({ id }: { id: string }) {
    closePregnancy(id);
    const p = data.pregnancies.find((x) => x.id === id);
    if (p) markBorn(p, Date.now());
    changed();
  },
  async hatch_eggs({ id }: { id: string }) {
    const p = data.pregnancies.find((x) => x.id === id);
    if (!p || !isIncubating(p)) return;
    const now = Date.now();
    p.hatchMs = Math.min(p.hatchMs ?? now, now);
    hatchDue(now);
    changed();
  },
  async set_avatar_eggs({ avatarId, on }: { avatarId: string; on: boolean }) {
    const a = data.avatars[avatarId];
    if (a) a.kind = on ? "egg" : null;
    // Its pregnancy (not laid yet) changes too (actions.rs set_avatar_eggs).
    const p = pregnancyFor(data, avatarId);
    if (p && p.endedMs == null) {
      p.kind = on ? "egg" : "human";
      if (p.labor) {
        p.labor.eggs = on;
        if (on) p.labor.waterFirst = false;
      }
    }
    changed();
  },
  async start_labor({ id }: { id: string }) {
    const p = data.pregnancies.find((x) => x.id === id);
    if (p && p.endedMs == null && !p.labor) {
      p.labor = newLabor(p, Date.now(), "you");
      changed();
    }
  },
  async delete_pregnancy({ id }: { id: string }) {
    removePregnancy(id);
    changed();
  },
  async set_current_pregnancy({ avatarId, id }: { avatarId: string | null; id: string | null }) {
    setCurrent(avatarId, id);
    changed();
  },
  async set_partner({ pregnancyId, person, name, random }: { pregnancyId: string; person: Person | null; name: string | null; random?: boolean }) {
    const p = data.pregnancies.find((x) => x.id === pregnancyId);
    if (!p) return;
    p.partner = chosenPartner(p.partner.candidates, person, name, random);
    // A pregnancy from in-game fun: credit that moment to whoever is chosen.
    if (p.conceivedMs != null) creditFun(p.conceivedMs, p.partner);
    changed();
  },
  async set_kick_mood({ pregnancyId, mood }: { pregnancyId: string; mood: KickMood | null }) {
    const p = data.pregnancies.find((x) => x.id === pregnancyId);
    if (!p) return;
    p.kickMood = mood;
    changed();
  },
  async set_waiting_partner({ timeMs, person, name, random }: { timeMs: number; person: Person | null; name: string | null; random?: boolean }) {
    const w = data.waiting.find((x) => x.timeMs === timeMs);
    if (!w) return;
    w.partner = chosenPartner(w.partner.candidates, person, name, random);
    creditFun(timeMs, w.partner);
    changed();
  },
  async save_avatar({ profile }: { profile: AvatarProfile }) {
    data.avatars[profile.id] = profile;
    changed();
  },
  async delete_avatar({ id }: { id: string }) {
    delete data.avatars[id];
    pruneGroups();
    changed();
  },
  async delete_avatars({ ids }: { ids: string[] }) {
    for (const id of ids) delete data.avatars[id];
    pruneGroups();
    changed();
  },
  async create_group({ name, avatarIds }: { name: string; avatarIds: string[] }) {
    const id = newId("grp");
    data.groups[id] = { id, name: name.trim() || `Group ${Object.keys(data.groups).length + 1}`, pregnancyId: null };
    try {
      avatarIds.forEach((a) => setAvatarGroup(a, id));
    } finally {
      pruneGroups();
      changed();
    }
    return id;
  },
  async set_avatar_group({ avatarId, groupId }: { avatarId: string; groupId: string | null }) {
    setAvatarGroup(avatarId, groupId);
    changed();
  },
  async rename_group({ id, name }: { id: string; name: string }) {
    if (data.groups[id] && name.trim()) data.groups[id].name = name.trim();
    changed();
  },
  async delete_group({ id }: { id: string }) {
    const members = groupMembers(data, id);
    if (members[0]) movePregnancy(id, members[0]);
    members.forEach((m) => (data.avatars[m].groupId = null));
    delete data.groups[id];
    data.waiting = data.waiting.filter((w) => w.avatarId !== id);
    changed();
  },
  async set_species_answer() {},
  async forget_person({ name, userId }: { name: string; userId: string | null }) {
    const same = (n: string | null, u: string | null) => (userId && u ? u === userId : n === name);
    data.myPartners = (data.myPartners ?? []).filter((m) => !samePartner(m, name, userId));
    data.instance.history = data.instance.history.filter((p) => !same(p.name, p.userId));
    data.funLog = data.funLog.filter((f) => !same(f.partnerName, f.partnerUserId));
    for (const p of data.pregnancies) {
      p.partner.candidates = p.partner.candidates.filter((c) => !same(c.name, c.userId));
      if (same(p.partner.name, p.partner.userId)) p.partner = { ...p.partner, status: "unknown", name: null, userId: null, avatarName: null, species: null };
    }
    changed();
  },
  /** Same as find_out_now / used_protection in actions.rs. */
  async find_out_now({ timeMs }: { timeMs: number }) {
    const w = data.waiting.find((x) => x.timeMs === timeMs);
    if (w) w.revealMs = Math.min(w.revealMs, Date.now());
    changed();
  },
  async used_protection({ timeMs }: { timeMs: number }) {
    const w = data.waiting.find((x) => x.timeMs === timeMs);
    if (!w) return;
    data.waiting = data.waiting.filter((x) => x !== w);
    const times = new Set([w.timeMs, ...(w.funTimes ?? []), ...(w.later ? [w.later.timeMs] : [])]);
    for (const f of data.funLog) if (times.has(f.timeMs)) Object.assign(f, { protected: true, took: null, waitMs: null });
    changed();
  },
  async check_problems() {
    return mockProblems().map((x) => x.problem);
  },
  async fix_problem({ id, fix }: { id: string; fix: number }) {
    const fn = mockProblems().find((x) => x.problem.id === id)?.fns[fix];
    if (!fn) return false;
    fn();
    changed();
    return true;
  },
  async set_my_partner({ name, userId, on }: { name: string; userId: string | null; on: boolean }) {
    const list = data.myPartners ?? [];
    const addedMs = list.find((m) => samePartner(m, name, userId))?.addedMs ?? Date.now();
    data.myPartners = list.filter((m) => !samePartner(m, name, userId));
    if (on && name.trim()) data.myPartners.push({ name: name.trim(), userId, addedMs });
    changed();
  },
  async test_notice() {
    // The preview has no VR apps running, so it's the desktop or nothing.
    if (!data.settings.notifications) throw new Error("Nothing's on to show it. Turn on Desktop notifications, or one of the VR apps (with it running).");
    return ["your desktop"];
  },
  async set_standing_height_now() {
    // The preview has no headset: pretend it measured 1.6 m.
    data.vrStandingM = 1.6;
    changed();
    return 1.6;
  },
  async forget_standing_height() {
    data.vrStandingM = null;
    changed();
  },
  async import_community_table() {
    return 0;
  },
  async save_journal_entry({ entry }: { entry: JournalEntry }) {
    const e = { ...entry, id: entry.id || `j_${Math.random().toString(36).slice(2, 10)}`, timeMs: entry.timeMs || Date.now() };
    const i = data.journal.findIndex((j) => j.id === e.id);
    if (i >= 0) data.journal[i] = e;
    else data.journal.push(e);
    changed();
    return structuredClone(e);
  },
  async delete_journal_entry({ id }: { id: string }) {
    data.journal = data.journal.filter((j) => j.id !== id);
    changed();
  },
  async add_keepsake({ keepsake }: { keepsake: Keepsake }) {
    return keepsake;
  },
  async pulse() {},
  async export_backup() {
    return JSON.stringify(data, null, 2);
  },
  async reset_data({ kind }: { kind: ResetKind }) {
    if (beforeUnity) throw new Error("Turn off Test in Unity first.");
    const fresh = emptyData();
    if (kind === "everything") data = fresh;
    if (kind === "avatars") {
      data.avatars = {};
      data.groups = {};
      data.pregnancies.forEach((p) => (p.avatarId = null));
    }
    if (kind === "pregnancies") {
      Object.assign(data, { pregnancies: [], activePregnancyId: null, waiting: [], lastReveal: null, journal: [], keepsakes: [] });
      Object.values(data.avatars).forEach((a) => (a.pregnancyId = null));
      Object.values(data.groups).forEach((g) => (g.pregnancyId = null));
    }
    if (kind === "partners") {
      data.funLog = [];
      data.instance.history = [];
      data.speciesAnswers = {};
      data.myPartners = [];
    }
    if (kind === "achievements") Object.assign(data, { achievements: {}, testAchievements: [] });
    if (kind === "settings") data.settings = fresh.settings;
    changed();
  },
  async import_backup({ json }: { json: string }) {
    if (beforeUnity) throw new Error("Turn off Test in Unity first.");
    data = { ...emptyData(), ...JSON.parse(json) };
    changed();
  },
  async get_mapping(): Promise<MappingInfo> {
    if (!mapping) mapping = (await import("../../config/osc-parameters.json")).default as unknown as Mapping;
    const bits = (all: boolean) =>
      Object.entries(mapping!.parameters)
        .filter(([, p]) => p.name && p.synced && (all || !p.optional))
        .reduce((s, [k, p]) => s + (p.type === "bool" ? 1 : (PARAM_BITS[k] ?? 8)), 0);
    return { mapping: structuredClone(mapping), path: "config/osc-parameters.json (preview)", syncedBits: bits(false), syncedBitsAll: bits(true) };
  },
  async save_mapping({ mapping: m }: { mapping: Mapping }) {
    // Same rule as the app: app parameters can't be in Sync.
    const app = new Set(Object.values(m.parameters).flatMap((p) => [p.name, ...(p.aliases ?? [])]).filter(Boolean));
    const bad = m.sync.filter((s) => app.has(s.name)).map((s) => s.name);
    if (bad.length) throw new Error(`${bad.join(", ")} is an app parameter, so it can't be in Sync.`);
    // Same locks as the app: built-in Sync entries stay (on/off, named), app flags and menu buttons keep their names.
    const def = (await import("../../config/osc-parameters.json")).default as unknown as Mapping;
    def.sync.forEach((d, i) => {
      const row = m.sync.find((s) => s.role === d.role);
      if (!row) m.sync.splice(Math.min(i, m.sync.length), 0, structuredClone(d));
      else Object.assign(row, { type: d.type, name: row.name.trim() || d.name });
    });
    for (const k of FIXED) if (def.parameters[k]) m.parameters[k] = structuredClone(def.parameters[k]);
    mapping = m;
  },
  async reset_mapping() {
    mapping = null;
  },
  async reload_mapping() {},
  async open_path() {},
  async set_sync_value({ name, value }: { name: string; value: number }) {
    data.syncValues = { ...data.syncValues, [name]: value };
    changed();
  },
  // PiShock in the preview: details kept in memory, nothing is ever sent.
  async get_pishock() {
    const label = (x: MockShocker) => (x.link === "piShockWeb" ? `share code …${x.target.slice(-3)}` : x.link === "piShockUsb" ? `hub id ${x.target}` : `id ${x.target.slice(0, 8)}…`);
    return {
      username: mockPi.username,
      hasKey: !!mockPi.apikey,
      hasToken: !!mockPi.openshockToken,
      openshockServer: mockPi.openshockServer,
      shockers: mockPi.shockers.map((x) => ({ key: x.key, link: x.link, name: x.name, label: label(x), id: x.link === "piShockWeb" ? null : x.target, role: { ...x.role } })),
    };
  },
  async save_pishock({ update }: { update: Record<string, string | undefined> }) {
    const t = (v: unknown) => String(v).trim();
    if (update.username !== undefined) mockPi.username = t(update.username);
    if (update.apikey !== undefined) mockPi.apikey = t(update.apikey);
    if (update.openshockToken !== undefined) mockPi.openshockToken = t(update.openshockToken);
    if (update.openshockServer !== undefined) {
      const v = t(update.openshockServer).replace(/\/+$/, "");
      if (v && !/^https?:\/\/\S+$/.test(v)) throw "The server address starts with https:// (or http://).";
      if (v !== mockPi.openshockServer) mockPi.shockers = mockPi.shockers.filter((x) => x.link !== "openShock");
      mockPi.openshockServer = v;
    }
    changed();
  },
  async add_shocker({ link, target, name }: { link: string; target: string; name: string }) {
    target = target.trim();
    if (!target) throw "Which shocker? It needs a share code or an id.";
    if (link === "piShockUsb" && !/^\d+$/.test(target)) throw "A hub's shocker id is a number.";
    if (mockPi.shockers.some((x) => x.link === link && x.target === target)) throw "That shocker is already in the list.";
    const key = `s${Date.now().toString(16)}${mockPi.shockers.length}`;
    const n = name.trim() || `Shocker ${mockPi.shockers.filter((x) => x.link === link).length + 1}`;
    mockPi.shockers.push({ key, link, target, name: n, role: { on: true, kicks: true, contractions: true, moments: true, shocks: false } });
    changed();
    return key;
  },
  async remove_shocker({ key }: { key: string }) {
    mockPi.shockers = mockPi.shockers.filter((x) => x.key !== key);
    changed();
  },
  async update_shocker({ key, name, role }: { key: string; name: string | null; role: MockShocker["role"] | null }) {
    const x = mockPi.shockers.find((y) => y.key === key);
    if (!x) throw "That shocker isn't in the list any more.";
    if (name?.trim()) x.name = name.trim();
    if (role) x.role = { ...role };
    changed();
  },
  async find_shockers({ link }: { link: string }) {
    if (link === "openShock" && !mockPi.openshockToken) throw "Fill in your OpenShock API token first.";
    return link === "piShockUsb"
      ? [{ id: "420", name: "Shocker 420", paused: false }, { id: "421", name: "Shocker 421", paused: false }]
      : [{ id: "00000000-0000-4000-8000-000000000001", name: "Preview hub: Left", paused: false }, { id: "00000000-0000-4000-8000-000000000002", name: "Preview hub: Right", paused: true }];
  },
  async test_pishock({ key, op }: { key: string; op: string }) {
    if (!mockPiReady()) throw "Fill in the login details first.";
    const x = mockPi.shockers.find((y) => y.key === key);
    if (op === "shock") {
      if (!mockPiArmed) throw "Arm shocks first.";
      if (!x?.role.on || !x.role.shocks) throw "This shocker isn't set to ⚡ May shock.";
      if (Date.now() - mockLastTestShock < 60_000) throw `At most one shock a minute: wait ${Math.ceil((60_000 - (Date.now() - mockLastTestShock)) / 1000)} more seconds.`;
      mockLastTestShock = Date.now();
    }
    return `Preview: would ${op} ${x?.name ?? "?"} (nothing sent)`;
  },
  async arm_pishock({ on }: { on: boolean }) {
    mockPiArmed = on;
    changed();
  },
  // The preview can't buzz anything: say what would happen.
  async test_feel({ ogb }: { ogb: boolean }) {
    console.info(`[preview] Feel it: test buzz on ${ogb ? "OGB" : "the controllers"}`);
  },
  async show_belly_here() {
    shownHere = data.instance.instance;
    changed();
  },
  async copy_details() {
    const st = status();
    const a = st.avatarId ? data.avatars[st.avatarId] : undefined;
    const line = (l?: string[] | null) => (l?.length ? `${l.length} parameters, belly ${l.includes("Pregnancy/Stage") ? "found" : "missing"}, ${l.filter((n) => n.startsWith("Pregnancy/")).length} for the app` : "not read yet");
    return [
      "Pregnancy OSC (preview)",
      `Linked: ${st.oscActive ? "yes" : "no"}`,
      `Avatar: ${a?.name ?? "none yet"}${a ? ` (${a.id})` : ""}`,
      `VRChat live list: ${line(st.avatarParams)}`,
      "VRChat's saved file: not found",
      `Saved in the app: ${line(a?.params)}`,
      `SPS sockets: ${st.spsFound.length} · plugs: ${st.spsPlugs?.length ?? 0}`,
      `Instance type: ${st.instanceKind ?? "unknown"}`,
      `Safety: belly hidden ${st.autoHidden ? "yes" : "no"}${st.safeMode ? " (VRChat Safe Mode)" : st.shownHere ? " (shown here)" : ""}, labor waiting ${st.laborHeld ? "yes" : "no"}`,
    ].join("\n");
  },
  async open_troubleshooting() {
    window.open("https://github.com/CukroTheOtter/pregnancy-osc/blob/main/docs/troubleshooting.md", "_blank");
  },
  async open_feedback_page({ bug }: { bug: boolean }) {
    window.open(`https://github.com/CukroTheOtter/pregnancy-osc/issues/new?template=${bug ? "bug_report" : "feature_request"}.yml`, "_blank");
  },
  async open_system_page({ page }: { page: string | null }) {
    window.open(`https://vrc-pregnancy.com/${page ?? ""}`, "_blank");
  },
  async default_log_dirs() {
    return [];
  },
  async quit_app() {},
  async app_version() {
    return "0.1.0";
  },
  // Pretend there's always a newer version so the Updates card can be previewed
  // (and no beta: betas turn themselves off, as when none is newer than the release).
  async check_update({ beta }: { beta: boolean }) {
    return { update: { version: "0.2.0", notes: "Browser preview: a pretend update.", beta: false }, betaOver: beta };
  },
  async install_update() {},
  async release_notes({ version }: { version: string }) {
    return `Version ${version}: browser preview

- Feel it: toys, controllers and shockers. Setup: https://github.com/CukroTheOtter/pregnancy-osc/blob/main/docs/feel-it.md
- Movement: pick Line, Dots or Bars on the kick chart.
- Switching avatars: no more belly flash.
- Home: a Quit app button at the bottom.`;
  },
  async open_note_link({ url }: { url: string }) {
    if (!url.startsWith("https://github.com/CukroTheOtter/pregnancy-osc/")) throw "Only links to the app's own GitHub page open from here.";
    window.open(url, "_blank");
  },
  async open_repo_page() {
    window.open("https://github.com/CukroTheOtter/pregnancy-osc", "_blank");
  },
  async open_vote_page({ id }: { id: string }) {
    if (id === "contact-log") window.open("https://feedback.vrchat.com/feature-requests/p/logs-should-report-more-contact-info", "_blank");
  },
  async open_release_page({ version }: { version: string | null }) {
    window.open(`https://github.com/CukroTheOtter/pregnancy-osc/releases${version ? `/tag/v${version}` : ""}`, "_blank");
  },
  // The browser preview has no network access to VRChat; show letters.
  async partner_picture() {
    return null;
  },
  async avatar_preview() {
    return null;
  },
  async add_avatar({ avatarId, name }: { avatarId: string; name: string | null }) {
    if (!/^avtr_[0-9a-f-]{36}$/i.test(avatarId.trim())) throw new Error("That isn't an avatar ID. It looks like avtr_ followed by letters and numbers.");
    if (data.avatars[avatarId]) throw new Error("That avatar is already in your list.");
    const p = { ...prof(avatarId.trim(), name?.trim() || "Unnamed avatar"), lastSeenMs: 0, params: [] as string[] };
    data.avatars[p.id] = p;
    changed();
    return p;
  },
  async dismiss_reveal() {
    if (data.lastReveal) data.lastReveal.seen = true;
    changed();
  },
  async restart_cycle() {
    data.settings.cycleAnchorMs = Date.now();
    changed();
  },
  async debug_woohoo({ outcome }: { outcome: boolean | null }) {
    const before = data.funLog.length;
    await woohoo(outcome);
    // Left out of achievements (pregsys-core marks its pregnancy too).
    if (data.funLog.length > before) data.funLog[data.funLog.length - 1].debug = true;
  },
  async debug_add_person({ name, userId }: { name: string; userId: string | null }) {
    if (!name.trim()) throw new Error("Give the test partner a name.");
    if (userId && !/^usr_[0-9a-f-]{36}$/i.test(userId.trim())) throw new Error("That isn't a user ID. It looks like usr_ followed by letters and numbers.");
    data.instance.present.push({ name: name.trim(), userId: userId?.trim() || null, avatarName: null, lastSeenMs: Date.now(), worldName: data.instance.worldName });
    changed();
    emit("instance-changed");
  },
  async debug_test_buddy({ index, on }: { index: number; on: boolean }) {
    const b = TEST_BUDDIES[index];
    if (on && !data.testBuddies?.includes(b.id)) {
      const now = Date.now();
      data.testBuddySince ??= now;
      data.testBuddies = [...(data.testBuddies ?? []), b.id];
      data.instance.present.push({ name: b.name, userId: b.id, avatarName: b.avatar, lastSeenMs: now, worldName: "Debug world" });
      for (const days of [9, 6, 2]) {
        data.funLog.push({ timeMs: now - days * 86_400_000 - index * 60_000, partnerName: b.name, partnerUserId: b.id, avatarId: data.currentAvatarId, worldName: "Debug world" });
      }
    } else if (!on) removeTestBuddy(b.id);
    changed();
    emit("instance-changed");
  },
  async debug_cancel_labor() {
    const p = pregnancyFor(data, data.currentAvatarId);
    if (!p) throw new Error("Not pregnant on this avatar.");
    if (!p.labor) throw new Error("Not in labor.");
    p.labor = null;
    changed();
  },
  async debug_new_woohoo_session() {
    woohooNote = null;
  },
  async debug_labor({ skip }: { skip: "minute" | "nextPhase" | "birth" | "prevPhase" | null }) {
    const p = pregnancyFor(data, data.currentAvatarId);
    if (!p) throw new Error("Not pregnant on this avatar.");
    const now = Date.now();
    if (skip === null) {
      if (p.labor) throw new Error("Already in labor.");
      p.labor = newLabor(p, now, "you");
      p.debug = true;
    } else {
      if (!p.labor) throw new Error("Not in labor yet.");
      // Same split as pregsys-core/src/labor.rs: early half, water 30%, pushing
      // 20%; eggs early 60%, laying 40% (no water).
      const total = data.settings.labor.minutes * 60_000;
      const eggs = !!p.labor.eggs;
      const ends = eggs ? [total * 0.6, total * 0.6, total] : [total * 0.5, total * 0.8, total];
      const at = Math.min(total, now - p.labor.startedMs + p.labor.elapsedMs);
      if (skip === "prevPhase") {
        // Back to the start of the phase before (pregsys-core/src/labor.rs skip).
        const i = eggs && p.labor.phase === "pushing" ? 1 : ["early", "active", "pushing"].indexOf(p.labor.phase);
        const back = [0, ends[0], ends[1]][Math.max(0, i - 1)];
        p.labor.elapsedMs -= at - back;
        p.debug = true;
        p.labor.phase = back < ends[0] ? "early" : "active";
        if (p.labor.phase === "early") p.labor.waterBrokeMs = null;
        changed();
        return;
      }
      const to = skip === "minute" ? at + 60_000 : skip === "birth" ? total : (ends.find((e) => e > at) ?? total);
      p.labor.elapsedMs += Math.min(total, to) - at;
      const now2 = Math.min(total, to);
      p.labor.phase = now2 < ends[0] ? "early" : now2 < ends[1] ? "active" : "pushing";
      p.debug = true;
      if (now2 >= total) {
        closePregnancy(p.id);
        markBorn(p, now);
      }
    }
    changed();
  },
  async debug_set_babies({ count }: { count: number }) {
    const n = Math.min(MAX_BABIES, Math.max(1, Math.round(count)));
    const p = pregnancyFor(data, data.currentAvatarId);
    if (p) {
      p.babyCount = n;
      p.babies = Array.from({ length: n }, (_, i) => p.babies[i] ?? baby(i));
      p.genders = Array.from({ length: n }, (_, i) => p.genders[i] ?? (Math.random() < 0.5 ? "girl" : "boy"));
      p.debug = true;
    } else {
      const w = pendingFor(data, data.currentAvatarId);
      if (!w) throw new Error("Not pregnant or waiting on this avatar.");
      w.babyCount = n;
      w.debug = true;
    }
    changed();
  },
  async debug_remove_person({ name, userId }: { name: string; userId: string | null }) {
    data.instance.present = data.instance.present.filter((p) => !(p.name === name && p.userId === userId));
    changed();
    emit("instance-changed");
  },
  async debug_picture() {
    throw new Error("The browser preview can't reach vrchat.com. Try this in the installed app.");
  },
  async debug_clear_test_achievements() {
    for (const id of data.testAchievements ?? []) delete data.achievements[id];
    data.testAchievements = [];
    changed();
  },
  async debug_kick({ strength }: { strength: "weak" | "strong" | "extreme" }) {
    const p = pregnancyFor(data, data.currentAvatarId);
    if (p) {
      (p.kicks ??= []).push({ timeMs: Date.now(), strength, debug: true });
      noteWorn(p, Date.now());
      changed();
    }
    emit("kick", strength);
  },
  /** engine.rs `gave`: giving while pregnant wakes the baby up. */
  async debug_unity({ on }: { on: boolean }) {
    if (on) beforeUnity ??= structuredClone(data);
    else stopUnity();
    changed();
  },
  async debug_give() {
    const p = pregnancyFor(data, data.currentAvatarId);
    if (p && !p.labor && data.settings.woohooWakes) wake(p, Date.now(), true);
  },
  async debug_reveal_now() {
    data.waiting.forEach((w) => (w.revealMs = Date.now()));
    changed();
  },
  async debug_set_cycle_day({ day }: { day: number }) {
    data.settings.cycleAnchorMs = Date.now() - ((Math.min(28.99, Math.max(1, day)) - 1) / 28) * cycleMs(data.settings);
    changed();
  },
  /** Preview helper: pretend a WooHoo happened. */
  async simulate_conception() {
    await woohoo(null);
  },
  /** Preview helper: pretend you switched avatar in VRChat. */
  async simulate_avatar({ id }: { id: string }) {
    data.currentAvatarId = id;
    changed();
  },
};

/** A running pregnancy comes along when the avatar mode changes (actions.rs scope_changed). */
function scopeChanged(old: Settings["syncScope"], share: string | null) {
  if (old === data.settings.syncScope) return;
  const isActive = (id: string | null | undefined) => !!id && data.pregnancies.some((p) => p.id === id && !p.endedMs);
  const created = (id: string | null | undefined) => data.pregnancies.find((p) => p.id === id)?.createdMs ?? 0;
  const worn = data.currentAvatarId;
  const groups = data.groups ?? {};
  if (data.settings.syncScope === "global") {
    if (isActive(data.activePregnancyId)) return;
    type Holder = { pregnancyId?: string | null };
    const holderOf = (a: string): Holder | undefined => {
      const g = data.avatars[a]?.groupId;
      return g && groups[g] ? groups[g] : data.avatars[a];
    };
    const holds = (h: Holder | undefined) => !!h && !(h as AvatarProfile).followGlobal && isActive(h.pregnancyId);
    const all: Holder[] = [...Object.values(groups), ...Object.values(data.avatars).filter((a) => !a.groupId || !groups[a.groupId])];
    const picked = share ? all.find((x) => x.pregnancyId === share) : undefined;
    const fromWorn = worn ? holderOf(worn) : undefined;
    const h = holds(picked) ? picked : holds(fromWorn) ? fromWorn : all.filter(holds).sort((a, b) => created(b.pregnancyId) - created(a.pregnancyId))[0];
    if (!h) return;
    data.activePregnancyId = h.pregnancyId ?? null;
    h.pregnancyId = null;
  } else {
    const id = data.activePregnancyId;
    if (!isActive(id)) return;
    const onOne = Object.values(groups).some((g) => g.pregnancyId === id) || Object.values(data.avatars).some((a) => a.followGlobal || a.pregnancyId === id);
    if (onOne) return;
    // The worn avatar, else the one it started on, whichever has none.
    const free = (a: string | null | undefined): a is string => !!a && !!data.avatars[a] && !pregnancyFor(data, a);
    const startedOn = data.pregnancies.find((p) => p.id === id)?.avatarId;
    const a = free(worn) ? worn : free(startedOn) ? startedOn : null;
    if (!a) return;
    const g = data.avatars[a].groupId;
    if (g && groups[g]) groups[g].pregnancyId = id;
    else data.avatars[a].pregnancyId = id;
    data.activePregnancyId = null;
  }
}

/** A WooHoo that didn't start labor (the engine's woohoo_note). */
let woohooNote: { text: string; at: number } | null = null;
/** A WooHoo while pregnant woke the baby up (driver.rs `wake_baby`, 15 min). */
let awakeUntil = 0;
/** engine.rs `wake_baby`: busy for 15 minutes, and kept on the pregnancy for the chart. */
function wake(p: Pregnancy, now: number, debug: boolean) {
  awakeUntil = now + 15 * 60_000;
  (p.wakes ??= []).push({ timeMs: now, debug });
  p.wakes.splice(0, Math.max(0, p.wakes.length - 100));
  changed();
}

async function woohoo(forced: boolean | null) {
  {
    const now = Date.now();
    const s = data.settings;
    const preg = pregnancyFor(data, data.currentAvatarId);
    if (preg) {
      // Kept in the history as "Already pregnant" (pregsys-core/src/actions.rs record_fun).
      const p = funPartner(now);
      data.funLog.push({ timeMs: now, partnerName: p.name, partnerUserId: p.userId, avatarId: data.currentAvatarId, worldName: data.instance.worldName, alreadyPregnant: true, testBuddiesHere: data.instance.present.map((x) => x.userId ?? "").filter(isTestBuddy) });
      changed();
      // Late on, a WooHoo can start labor (same chance as pregsys-core/src/labor.rs).
      const week = progress(preg.timeline, now) * 40;
      const chance = week < 37 ? 0 : Math.min(0.75, 0.25 + ((week - 37) / 3) * 0.5);
      const roll = forced === null ? Math.random() : forced ? 0 : 1;
      const partnerAway = !!s.labor.waitsForPartner && !!preg.partner.name && !data.instance.present.some((x) => x.name === preg.partner.name);
      woohooNote = null;
      // Every preview WooHoo comes from the debug or preview tools.
      if (s.woohooWakes) wake(preg, now, true);
      if (s.labor.woohooStarts && !preg.labor && !partnerAway && roll < chance) {
        preg.labor = newLabor(preg, now, "wooHoo");
        changed();
      } else if (s.labor.woohooStarts && !preg.labor && week >= 37) {
        const text = partnerAway ? "WooHoo noticed, but labor waits for the other parent." : `WooHoo noticed, but labor didn't start (${Math.round(chance * 100)}% chance). Next try after a ${s.sps.gapSeconds % 60 ? `${s.sps.gapSeconds}-second` : `${s.sps.gapSeconds / 60}-minute`} break.`;
        woohooNote = { text, at: now };
      }
      return;
    }
    const guessed = funPartner(now);
    const partner = s.partnersOnly ? onlyPartners(guessed) : guessed;
    if (!partner) {
      // Kept in the history as "Not a partner" (record_fun in actions.rs).
      data.funLog.push({ timeMs: now, partnerName: guessed.name, partnerUserId: guessed.userId, avatarId: data.currentAvatarId, worldName: data.instance.worldName, notPartner: true, testBuddiesHere: data.instance.present.map((x) => x.userId ?? "").filter(isTestBuddy) });
      woohooNote = { text: "WooHoo noticed, but not with one of your 💞 partners, so it doesn't count (Settings > Detecting WooHoos).", at: now };
      changed();
      return;
    }
    data.funLog.push({ timeMs: now, partnerName: partner.name, partnerUserId: partner.userId, avatarId: data.currentAvatarId, worldName: data.instance.worldName, took: s.fertility ? null : true, waitMs: s.fertility ? null : now, testBuddiesHere: data.instance.present.map((x) => x.userId ?? "").filter(isTestBuddy) });
    if (!s.fertility) {
      createPregnancy({ source: "conception", partner });
      changed();
      emit("conception");
      return;
    }
    s.cycleAnchorMs ??= now;
    const day = dayNow(s, now);
    const c = chance(day, s.fertilityPeak);
    const existing = pendingFor(data, data.currentAvatarId);
    const positive = forced ?? Math.random() < c;
    if (existing) {
      existing.funTimes = [...(existing.funTimes ?? []), now];
      existing.revealMs = Math.min(existing.revealMs, now + graceMs(s));
      if (!existing.positive && positive) Object.assign(existing, { positive, later: { timeMs: now, partner, worldName: data.instance.worldName } });
      if (existing.partner.name == null) existing.partner = partner;
    } else {
      data.waiting.push({ timeMs: now, revealMs: now + graceMs(s), chance: c, cycleDay: day, positive, ...rollBabies(data.currentAvatarId), partner, avatarId: owner(data, data.currentAvatarId), worldName: data.instance.worldName, funTimes: [now] });
    }
    changed();
    emit("fun");
  }
}
