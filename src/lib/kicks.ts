// The Movement chart: kicks in this (or the pregnancy's last) VRChat session,
// or the 24 hours up to its last kick when there's no session to show.

import type { KickStrength, VrchatRun } from "./types";

export const HOUR_MS = 3_600_000;
const MIN_MS = 60_000;

export interface KickHour {
  startMs: number;
  weak: number;
  strong: number;
  extreme: number;
  total: number;
}

type Kick = { timeMs: number; strength: KickStrength };

/** 24 hours, oldest first; the last one is the hour you're in now. */
export function kickHours(kicks: Kick[], now: number): KickHour[] {
  const top = new Date(now);
  top.setMinutes(0, 0, 0);
  return fill(kicks, top.getTime() - 23 * HOUR_MS, HOUR_MS, 24, now);
}

/** Bar sizes, smallest first: a session gets the smallest that fits in 24 bars. */
const STEPS = [5, 10, 15, 30, 60, 120, 180, 240, 360, 720, 1440].map((m) => m * MIN_MS);

/** A session's kicks in bars of an even size (whole clock minutes/hours), oldest first. */
export function kickBins(kicks: Kick[], fromMs: number, toMs: number): { bins: KickHour[]; binMs: number } {
  const span = Math.max(1, toMs - fromMs);
  const binMs = STEPS.find((s) => span / s <= 24) ?? STEPS[STEPS.length - 1];
  // Line the bars up with the local clock (an hour bar starts at :00).
  const off = new Date(fromMs).getTimezoneOffset() * MIN_MS;
  const first = Math.floor((fromMs - off) / binMs) * binMs + off;
  const count = Math.max(1, Math.ceil((toMs - first) / binMs));
  const inside = kicks.filter((k) => k.timeMs >= fromMs);
  return { bins: fill(inside, first, binMs, count, toMs), binMs };
}

function fill(kicks: Kick[], first: number, binMs: number, count: number, end: number): KickHour[] {
  const bins: KickHour[] = Array.from({ length: count }, (_, i) => ({ startMs: first + i * binMs, weak: 0, strong: 0, extreme: 0, total: 0 }));
  for (const k of kicks) {
    const i = Math.floor((k.timeMs - first) / binMs);
    if (i < 0 || i >= count || k.timeMs > end) continue;
    bins[i][k.strength]++;
    bins[i].total++;
  }
  return bins;
}

/** An SVG path through the points, smoothly curved (it never overshoots below a flat stretch by much). */
export function smoothPath(pts: [number, number][]): string {
  if (!pts.length) return "";
  const r = (n: number) => Math.round(n * 10) / 10;
  if (pts.length === 1) return `M${r(pts[0][0] - 4)},${r(pts[0][1])} L${r(pts[0][0] + 4)},${r(pts[0][1])}`;
  let d = `M${r(pts[0][0])},${r(pts[0][1])}`;
  for (let i = 0; i < pts.length - 1; i++) {
    const [p0, p1, p2, p3] = [pts[i - 1] ?? pts[i], pts[i], pts[i + 1], pts[i + 2] ?? pts[i + 1]];
    const c1 = [p1[0] + (p2[0] - p0[0]) / 6, p1[1] + (p2[1] - p0[1]) / 6];
    const c2 = [p2[0] - (p3[0] - p1[0]) / 6, p2[1] - (p3[1] - p1[1]) / 6];
    d += ` C${r(c1[0])},${r(c1[1])} ${r(c2[0])},${r(c2[1])} ${r(p2[0])},${r(p2[1])}`;
  }
  return d;
}

/** Woken by a WooHoo: busier for this long after (movement.rs `WAKE_MS`). */
export const WAKE_MS = 15 * 60_000;

/** For each bar: whether a kick in it said your partner was there. */
export function partnerBars(kicks: { timeMs: number; partnerHere?: boolean }[], first: number, binMs: number, count: number): boolean[] {
  const out = Array.from({ length: count }, () => false);
  for (const k of kicks) {
    const i = Math.floor((k.timeMs - first) / binMs);
    if (k.partnerHere && i >= 0 && i < count) out[i] = true;
  }
  return out;
}

/** Stretches of `true` in a row, as [first, last] indexes. */
export function runs(flags: boolean[]): [number, number][] {
  const out: [number, number][] = [];
  flags.forEach((on, i) => {
    if (!on) return;
    const last = out.at(-1);
    if (last && last[1] === i - 1) last[1] = i;
    else out.push([i, i]);
  });
  return out;
}

/** The wake-ups that overlap [fromMs, toMs], cut to fit (`atMs` is when the WooHoo was). */
export function wakeWindows(wakes: { timeMs: number }[], fromMs: number, toMs: number): { atMs: number; fromMs: number; toMs: number }[] {
  return wakes
    .filter((w) => w.timeMs < toMs && w.timeMs + WAKE_MS > fromMs)
    .map((w) => ({ atMs: w.timeMs, fromMs: Math.max(fromMs, w.timeMs), toMs: Math.min(toMs, w.timeMs + WAKE_MS) }));
}

/** The busiest bar (the latest one on a tie), or null with no kicks. */
export function busiest(hours: KickHour[]): KickHour | null {
  let best: KickHour | null = null;
  for (const h of hours) if (h.total && (!best || h.total >= best.total)) best = h;
  return best;
}

export interface KickSession {
  fromMs: number;
  toMs: number;
  /** VRChat is running in it now. */
  live: boolean;
}

/**
 * The session to show: this VRChat run while you wear the avatar, else the
 * latest run with one of its kicks (null: none). `current` is this (or the
 * last) run; `runs` the earlier ones. A run with no known end ends at its last
 * kick (or the next run's start).
 */
export function pickSession(
  kicks: Kick[],
  runs: VrchatRun[],
  current: VrchatRun | null,
  running: boolean,
  worn: boolean,
  now: number,
): KickSession | null {
  if (current && running && worn) return { fromMs: current.sinceMs, toMs: now, live: true };
  const all = [...runs, ...(current ? [current] : [])].sort((a, b) => a.sinceMs - b.sinceMs);
  for (let i = all.length - 1; i >= 0; i--) {
    const r = all[i];
    const live = running && r === current;
    const cap = live ? now : (r.untilMs ?? all[i + 1]?.sinceMs ?? now);
    const inside = kicks.filter((k) => k.timeMs >= r.sinceMs && k.timeMs <= cap);
    if (!inside.length) continue;
    const toMs = live ? now : (r.untilMs ?? inside.at(-1)!.timeMs);
    return { fromMs: r.sinceMs, toMs, live };
  }
  return null;
}

/** Gaps shorter than this aren't shown (a quick avatar reload). */
export const OFF_MIN_MS = 2 * 60_000;

/**
 * The stretches of [fromMs, toMs] you weren't wearing the pregnancy (its
 * avatar or one in its group, with VRChat linked). Only from when wearing was
 * first noted: older pregnancies have none, so nothing is greyed out.
 * `wornNow`: you wear it right now, so the last stretch runs to `toMs`.
 */
export function offStretches(worn: { fromMs: number; toMs: number }[], fromMs: number, toMs: number, wornNow: boolean): { fromMs: number; toMs: number }[] {
  if (!worn.length) return [];
  const spans = worn.map((w, i) => (wornNow && i === worn.length - 1 ? { ...w, toMs: Math.max(w.toMs, toMs) } : w));
  const out: { fromMs: number; toMs: number }[] = [];
  let at = Math.max(fromMs, spans[0].fromMs);
  for (const w of spans) {
    if (w.toMs <= at) continue;
    if (w.fromMs >= toMs) break;
    if (w.fromMs - at >= OFF_MIN_MS) out.push({ fromMs: at, toMs: w.fromMs });
    at = Math.max(at, w.toMs);
  }
  if (toMs - at >= OFF_MIN_MS) out.push({ fromMs: at, toMs });
  return out;
}
