// One API for the UI. Inside the app it calls Rust; in a plain browser
// (npm run dev) it uses the mock so the UI can still be previewed.

import type { AppData, AvatarProfile, JournalEntry, Keepsake, Mapping, MappingInfo, KickMood, NewPregnancy, Person, Pregnancy, Settings, Status } from "./types";

export const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function call<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  if (inTauri) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<T>(cmd, args);
  }
  const { mock } = await import("./mock");
  const fn = (mock as unknown as Record<string, (a: Record<string, unknown>) => Promise<T>>)[cmd];
  if (!fn) throw new Error(`mock has no ${cmd}`);
  // Like the real IPC: arguments travel as plain JSON, never live UI state.
  return fn(JSON.parse(JSON.stringify(args)));
}

export async function listen<T>(event: string, cb: (payload: T) => void): Promise<() => void> {
  if (inTauri) {
    const { listen } = await import("@tauri-apps/api/event");
    return listen<T>(event, (e) => cb(e.payload));
  }
  const { mockListen } = await import("./mock");
  return mockListen(event, (p) => cb(p as T));
}

export const api = {
  getData: () => call<AppData>("get_data"),
  getStatus: () => call<Status>("get_status"),
  takeLoadWarning: () => call<string | null>("take_load_warning"),
  /** `share`: switching to one pregnancy for every avatar, the pregnancy picked to share. */
  saveSettings: (settings: Settings, share: string | null = null) => call<string | null>("save_settings", { settings, share }),
  createPregnancy: (opts: NewPregnancy) => call<Pregnancy>("create_pregnancy", { opts }),
  savePregnancy: (pregnancy: Pregnancy) => call<void>("save_pregnancy", { pregnancy }),
  endPregnancy: (id: string) => call<void>("end_pregnancy", { id }),
  deletePregnancy: (id: string) => call<void>("delete_pregnancy", { id }),
  setCurrentPregnancy: (avatarId: string | null, id: string | null) => call<void>("set_current_pregnancy", { avatarId, id }),
  setKickMood: (pregnancyId: string, mood: KickMood | null) => call<void>("set_kick_mood", { pregnancyId, mood }),
  setPartner: (pregnancyId: string, person: Person | null, name: string | null, random = false) => call<void>("set_partner", { pregnancyId, person, name, random }),
  setWaitingPartner: (timeMs: number, person: Person | null, name: string | null, random = false) =>
    call<void>("set_waiting_partner", { timeMs, person, name, random }),
  saveAvatar: (profile: AvatarProfile) => call<void>("save_avatar", { profile }),
  deleteAvatar: (id: string) => call<void>("delete_avatar", { id }),
  deleteAvatars: (ids: string[]) => call<void>("delete_avatars", { ids }),
  createGroup: (name: string, avatarIds: string[]) => call<string>("create_group", { name, avatarIds }),
  setAvatarGroup: (avatarId: string, groupId: string | null) => call<void>("set_avatar_group", { avatarId, groupId }),
  renameGroup: (id: string, name: string) => call<void>("rename_group", { id, name }),
  deleteGroup: (id: string) => call<void>("delete_group", { id }),
  setSpeciesAnswer: (key: string, species: string) => call<void>("set_species_answer", { key, species }),
  forgetPerson: (name: string, userId: string | null) => call<void>("forget_person", { name, userId }),
  findOutNow: (timeMs: number) => call<void>("find_out_now", { timeMs }),
  usedProtection: (timeMs: number) => call<void>("used_protection", { timeMs }),
  checkProblems: () => call<import("./types").Problem[]>("check_problems"),
  fixProblem: (id: string, fix: number) => call<boolean>("fix_problem", { id, fix }),
  setMyPartner: (name: string, userId: string | null, on: boolean) => call<void>("set_my_partner", { name, userId, on }),
  forgetStandingHeight: () => call<void>("forget_standing_height"),
  setStandingHeightNow: () => call<number>("set_standing_height_now"),
  testNotice: () => call<string[]>("test_notice"),
  importCommunityTable: (json: string) => call<number>("import_community_table", { json }),
  saveJournalEntry: (entry: JournalEntry) => call<JournalEntry>("save_journal_entry", { entry }),
  deleteJournalEntry: (id: string) => call<void>("delete_journal_entry", { id }),
  addKeepsake: (keepsake: Keepsake) => call<Keepsake>("add_keepsake", { keepsake }),
  pulse: (key: string, ms?: number) => call<void>("pulse", { key, ms: ms ?? null }),
  exportBackup: () => call<string>("export_backup"),
  importBackup: (json: string) => call<void>("import_backup", { json }),
  resetData: (kind: import("./types").ResetKind) => call<void>("reset_data", { kind }),
  getMapping: () => call<MappingInfo>("get_mapping"),
  saveMapping: (mapping: Mapping) => call<void>("save_mapping", { mapping }),
  resetMapping: () => call<void>("reset_mapping"),
  reloadMapping: () => call<void>("reload_mapping"),
  openPath: (path: string) => call<void>("open_path", { path }),
  /** The Pregnancy System's website: home, "get" (the package) or "social" (links and support). */
  openSystemPage: (page?: "get" | "social") => call<void>("open_system_page", { page: page ?? null }),
  /** GitHub's suggestion form, or its bug report form. */
  openFeedbackPage: (bug = false) => call<void>("open_feedback_page", { bug }),
  openTroubleshooting: () => call<void>("open_troubleshooting"),
  /** A short report to paste when asking for help (see pregsys-core/src/report.rs). */
  copyDetails: () => call<string>("copy_details"),
  setSyncValue: (name: string, value: number) => call<void>("set_sync_value", { name, value }),
  /** Shows the belly in this instance only (Settings > Safety hides it here). */
  showBellyHere: () => call<void>("show_belly_here"),
  /** Feel it: a test buzz on OGB (true) or the controllers (false). */
  testFeel: (ogb: boolean) => call<void>("test_feel", { ogb }),
  /** The shocker's details (keys and tokens only as "saved"). */
  getPishock: () => call<import("./types").ShockerAccount>("get_pishock"),
  /** Only the fields that are set change. */
  savePishock: (update: import("./types").ShockerAccountUpdate) => call<void>("save_pishock", { update }),
  /** The shockers on the USB hub or the OpenShock account. */
  findShockers: (link: import("./types").ShockerLink) => call<import("./types").FoundShocker[]>("find_shockers", { link }),
  /** A short vibrate, a beep, or a test shock (guarded and limited like real ones) on one shocker; what it said. */
  testPishock: (key: string, op: "vibrate" | "beep" | "shock") => call<string>("test_pishock", { key, op }),
  /** Adds a shocker (share code, hub id or OpenShock id); its key. */
  addShocker: (link: import("./types").ShockerLink, target: string, name: string) => call<string>("add_shocker", { link, target, name }),
  removeShocker: (key: string) => call<void>("remove_shocker", { key }),
  /** Renames a shocker and/or changes what it does (null leaves it). */
  updateShocker: (key: string, name: string | null, role: import("./types").ShockerRole | null) => call<void>("update_shocker", { key, name, role }),
  /** Arms or disarms shocks for this run only. */
  armPishock: (on: boolean) => call<void>("arm_pishock", { on }),
  defaultLogDirs: () => call<string[]>("default_log_dirs"),
  quitApp: () => call<void>("quit_app"),
  appVersion: () => call<string>("app_version"),
  checkUpdate: (beta: boolean) => call<import("./types").UpdateCheck>("check_update", { beta }),
  /** Downloads and installs; the app closes and opens again. */
  installUpdate: () => call<void>("install_update"),
  /** A version's release notes from GitHub (null: no release for it). */
  releaseNotes: (version: string) => call<string | null>("release_notes", { version }),
  /** A version's release page on GitHub, or all of them. */
  /** A link from the What's new notes (only into the app's own GitHub). */
  openNoteLink: (url: string) => call<void>("open_note_link", { url }),
  /** The app's GitHub page (to star it). */
  openRepoPage: () => call<void>("open_repo_page"),
  /** A VRChat feature request that would help the app (Settings > Help the app). */
  openVotePage: (id: string) => call<void>("open_vote_page", { id }),
  openReleasePage: (version: string | null) => call<void>("open_release_page", { version }),
  simulateConception: () => call<void>("simulate_conception"),
  partnerPicture: (userId: string) => call<string | null>("partner_picture", { userId }),
  giveBirth: (id: string) => call<void>("give_birth", { id }),
  startLabor: (id: string) => call<void>("start_labor", { id }),
  /** Eggs: they hatch now. */
  hatchEggs: (id: string) => call<void>("hatch_eggs", { id }),
  /** The avatar's Eggs switch (its pregnancy, not laid yet, changes too). */
  setAvatarEggs: (avatarId: string, on: boolean) => call<void>("set_avatar_eggs", { avatarId, on }),
  debugWoohoo: (outcome: boolean | null) => call<void>("debug_woohoo", { outcome }),
  debugRevealNow: () => call<void>("debug_reveal_now"),
  /** Debug: add Test Buddy, or remove them and everything they touched. */
  debugTestBuddy: (index: number, on: boolean) => call<void>("debug_test_buddy", { index, on }),
  /** Debug: start labor (null), move it along, or back a phase. */
  debugLabor: (skip: "minute" | "nextPhase" | "birth" | "prevPhase" | null) => call<void>("debug_labor", { skip }),
  /** Debug: labor never happened (the pregnancy goes on). */
  debugCancelLabor: () => call<void>("debug_cancel_labor"),
  /** Debug: end the SPS WooHoo session, so the next one counts right away. */
  debugNewWoohooSession: () => call<void>("debug_new_woohoo_session"),
  /** Debug: how many babies (1 to 4) on this pregnancy or grace period. */
  debugSetBabies: (count: number) => call<void>("debug_set_babies", { count }),
  debugGive: () => call<void>("debug_give"),
  debugUnity: (on: boolean) => call<void>("debug_unity", { on }),
  debugKick: (strength: import("./types").KickStrength) => call<void>("debug_kick", { strength }),
  debugClearTestAchievements: () => call<void>("debug_clear_test_achievements"),
  debugAddPerson: (name: string, userId: string | null) => call<void>("debug_add_person", { name, userId }),
  debugRemovePerson: (name: string, userId: string | null) => call<void>("debug_remove_person", { name, userId }),
  debugPicture: (userId: string) => call<string | null>("debug_picture", { userId }),
  debugSetCycleDay: (day: number) => call<void>("debug_set_cycle_day", { day }),
  avatarPreview: (avatarId: string) => call<import("./types").AvatarPreview | null>("avatar_preview", { avatarId }),
  addAvatar: (avatarId: string, name: string | null) => call<import("./types").AvatarProfile>("add_avatar", { avatarId, name }),
  dismissReveal: () => call<void>("dismiss_reveal"),
  restartCycle: () => call<void>("restart_cycle"),
  /** Browser preview only: pretend you switched avatar. */
  simulateAvatar: (id: string) => call<void>("simulate_avatar", { id }),
};

/** Saves text to a file the user picks (app) or downloads it (browser). */
export async function saveTextFile(defaultName: string, text: string, ext = "json"): Promise<boolean> {
  return saveBlob(defaultName, new Blob([text], { type: ext === "json" ? "application/json" : "text/plain" }), ext);
}

export async function saveBlob(defaultName: string, blob: Blob, ext: string): Promise<boolean> {
  const fileName = defaultName.endsWith(`.${ext}`) ? defaultName : `${defaultName}.${ext}`;
  if (inTauri) {
    // Webview downloads aren't reliable on every platform: use a save dialog.
    const { save } = await import("@tauri-apps/plugin-dialog");
    const path = await save({ defaultPath: fileName, filters: [{ name: ext.toUpperCase(), extensions: [ext] }] });
    if (!path) return false;
    const bytes = Array.from(new Uint8Array(await blob.arrayBuffer()));
    await call<void>("write_file", { path, bytes });
    return true;
  }
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = fileName;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 5000);
  return true;
}

/** Asks the user for a text file and returns its contents. */
export function pickTextFile(accept = ".json,application/json"): Promise<string | null> {
  return new Promise((resolve) => {
    const input = document.createElement("input");
    input.type = "file";
    input.accept = accept;
    input.onchange = async () => {
      const f = input.files?.[0];
      resolve(f ? await f.text() : null);
    };
    input.oncancel = () => resolve(null);
    input.click();
  });
}

/** Folder picker (app only). */
export async function pickFolder(): Promise<string | null> {
  if (!inTauri) return null;
  const { open } = await import("@tauri-apps/plugin-dialog");
  const r = await open({ directory: true, multiple: false, title: "Choose the VRChat log folder" });
  return typeof r === "string" ? r : null;
}
