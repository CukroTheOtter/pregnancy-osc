// Friendly names and explanations for the app's own avatar parameters.

import type { AvatarProfile, Mapping, SyncRole } from "./types";

export const PARAM_INFO: Record<string, { label: string; text: string }> = {
  stage: { label: "Belly size", text: "0 to 1. The app writes this." },
  bellyExtra: { label: "Extra size", text: "0 to 1. Bigger for twins and more, then growing past the due date. For the SDK's Bigger Belly." },
  appActive: { label: "App is running", text: "True while the app runs, so the avatar can pause its own counter." },
  appHeartbeat: { label: "Heartbeat", text: "Flips every second. If it stops, the app has closed." },
  fertileLevel: { label: "Fertile level", text: "0 low, 1 medium, 2 high, 3 peak." },
  waiting: { label: "Waiting", text: "True during the grace period after a WooHoo." },
  babyCount: { label: "Baby count", text: "How many babies, from the start (even before the app shows it). 0 when not pregnant." },
  fetalMovement: { label: "Fetal movement", text: "The kick everyone sees. Older avatars: the values sent are set under Kick values below." },
  kickRequest: { label: "Kick request", text: "How hard: 1 little, 2 strong, 3 big, 4 contraction. The avatar picks the kick. Not synced." },
  labor: { label: "Labor", text: "0 none, 1 early labor, 2 water broke, 3 pushing (laying, for eggs), 4 born (laid). Eggs never send 2. Contractions go to Fetal movement." },
  controlStart: { label: "Menu: Start", text: "Button in the avatar's App Controls menu. Starts a pregnancy; held 2 seconds from week 37, starts labor." },
  controlPause: { label: "Menu: Pause", text: "Button in the avatar's App Controls menu. Pauses or resumes." },
  controlStop: { label: "Menu: Stop", text: "Button in the avatar's App Controls menu. Hold 2 seconds to end the pregnancy." },
};

/** The app can't work on an avatar without these. */
export const REQUIRED = ["stage", "appActive", "appHeartbeat"];

/** Optional parameters, by the feature each one turns on (`any`: one of the keys is enough). */
export const FEATURES: { label: string; keys: string[]; any?: boolean }[] = [
  { label: "Bigger belly", keys: ["bellyExtra"] },
  { label: "Kicks", keys: ["fetalMovement", "kickRequest"], any: true },
  { label: "Labor", keys: ["labor"] },
  { label: "Menu buttons", keys: ["controlStart", "controlPause", "controlStop"] },
  { label: "Fertile level", keys: ["fertileLevel"] },
  { label: "Waiting", keys: ["waiting"] },
  { label: "Baby count", keys: ["babyCount"] },
];

/** Every app parameter: required first, then features. */
export const PARAM_ORDER = [...REQUIRED, ...FEATURES.flatMap((f) => f.keys)];

/** The app's own menu buttons: names fixed, made for this app by the SDK. */
export const FIXED = ["controlStart", "controlPause", "controlStop"];

/** Built-in Sync entries, by role. */
export const SYNC_ROLES: Record<SyncRole, string> = { hideBelly: "🙈 Hide belly", fetalSounds: "🔊 Fetal sounds", visibility: "👀 Who sees it" };
export const SYNC_ROLE_TYPES: Record<SyncRole, "bool" | "int"> = { hideBelly: "bool", fetalSounds: "bool", visibility: "int" };
export const SYNC_ROLE_NAMES: Record<SyncRole, string> = { hideBelly: "Pregnancy/HideBelly", fetalSounds: "Pregnancy/FetalSounds", visibility: "Pregnancy/Visibility" };

/** Friendly name for a Sync entry (your own ones show their parameter name). */
export function syncLabel(row: { name: string; role?: SyncRole }): string {
  return row.role ? SYNC_ROLES[row.role] : row.name;
}

/** Whether an avatar has a parameter (null: not checked yet, or the parameter is off). */
export function hasParam(mapping: Mapping | null | undefined, p: AvatarProfile | null | undefined, key: string): boolean | null {
  if (!mapping || !p || p.params.length === 0) return null;
  const custom = FIXED.includes(key) ? undefined : p.paramNames?.[key];
  const def = mapping.parameters[key];
  const names = custom ? [custom] : def?.name ? [def.name, ...(def.aliases ?? [])] : [];
  if (!names.length) return null;
  return names.some((n) => p.params.includes(n));
}

/** Whether the avatar can kick: it has FetalMovement or KickRequest (null: unknown). */
export function canKick(mapping: Mapping | null | undefined, p: AvatarProfile | null | undefined): boolean | null {
  const a = hasParam(mapping, p, "fetalMovement");
  const b = hasParam(mapping, p, "kickRequest");
  if (a || b) return true;
  return a === null && b === null ? null : false;
}
