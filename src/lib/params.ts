// Friendly names and explanations for the app's own avatar parameters.

import type { AvatarProfile, Mapping, SyncRole } from "./types";

export const PARAM_INFO: Record<string, { label: string; text: string }> = {
  stage: { label: "Belly size", text: "0 flat to 1 full term. The only one your avatar must have for the belly to work." },
  bellyExtra: { label: "Extra size", text: "Extra size on top of full term, 0 to 1 (twins and more, overdue)." },
  appActive: { label: "App is running", text: "On while the app is running." },
  appHeartbeat: { label: "Heartbeat", text: "Flips every second while the app is running." },
  fertileLevel: { label: "Fertile level", text: "0 low, 1 medium, 2 high, 3 peak." },
  waiting: { label: "Waiting", text: "On while waiting to find out after a WooHoo." },
  babyCount: { label: "Baby count", text: "How many babies. 0 when not pregnant." },
  fetalMovement: { label: "Kicks", text: "0 none, 1 little, 2 strong, 3 big, 4 contraction." },
  labor: { label: "Labor", text: "0 none, 1 early labor, 2 water broke, 3 pushing, 4 born." },
  controlStart: { label: "Menu: Start", text: "Menu button the app listens to. Starts a pregnancy; held 2 seconds from week 37, starts labor." },
  controlPause: { label: "Menu: Pause", text: "Menu button the app listens to. Pauses or resumes." },
  controlStop: { label: "Menu: Stop", text: "Menu button the app listens to. Hold 2 seconds to end the pregnancy." },
};

/**
 * Bits to set on each int/float in the avatar's VRC Expression Parameters. Keep in step with
 * `recommended_bits` in `pregsys-core/src/mapping.rs` and docs/osc-parameters.md. Kicks (3 bits)
 * assume the values 0 to 4.
 */
export const PARAM_BITS: Record<string, number> = { stage: 7, bellyExtra: 7, fertileLevel: 2, babyCount: 4, fetalMovement: 3, labor: 3 };

/** The built-in Sync entries' bits. */
export const SYNC_BITS: Record<SyncRole, number> = { hideBelly: 1, fetalSounds: 1, visibility: 2 };

/** The bits label for a badge: parameters that aren't synced are local, 0 bits. */
export function bitsLabel(key: string, def: { type: string; synced?: boolean }): string {
  if (!def.synced) return "0 bits · local";
  const b = def.type === "bool" ? 1 : (PARAM_BITS[key] ?? 8);
  return `${b} bit${b === 1 ? "" : "s"}`;
}

/** The app can't work on an avatar without these. */
export const REQUIRED = ["stage", "appActive", "appHeartbeat"];

/** Optional parameters, by the feature each one turns on (`any`: one of the keys is enough). */
export const FEATURES: { label: string; keys: string[]; any?: boolean }[] = [
  { label: "Bigger belly", keys: ["bellyExtra"] },
  { label: "Kicks", keys: ["fetalMovement"] },
  { label: "Labor", keys: ["labor"] },
  { label: "Menu buttons", keys: ["controlStart", "controlPause", "controlStop"] },
  { label: "Fertile level", keys: ["fertileLevel"] },
  { label: "Waiting", keys: ["waiting"] },
  { label: "Baby count", keys: ["babyCount"] },
];

/** Every app parameter: required first, then features. */
export const PARAM_ORDER = [...REQUIRED, ...FEATURES.flatMap((f) => f.keys)];

/** The app's own flags and menu buttons: names fixed, made for this app by the SDK. Keep in step with `FIXED_KEYS` in mapping.rs. */
export const FIXED = ["appActive", "appHeartbeat", "controlStart", "controlPause", "controlStop"];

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
