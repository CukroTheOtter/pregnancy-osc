<script lang="ts">
  import { shownName } from "../lib/privacy";
  import { onMount, setContext, untrack } from "svelte";
  import Toggle from "../components/Toggle.svelte";
  import Section, { FILTER_KEY, type SectionFilter } from "../components/Section.svelte";
  import AccentPicker from "../components/AccentPicker.svelte";
  import { forgetHeight, hipWarning, setHeightNow } from "../lib/posture";
  import DebugPanel from "../components/DebugPanel.svelte";
  import HeightDoubt from "../components/HeightDoubt.svelte";
  import LinkInfo from "../components/LinkInfo.svelte";
  import TroubleshootCard from "../components/TroubleshootCard.svelte";
  import { app, checkForUpdate, showWhatsNew, confirmAsk, errorToast, settingsChanged, settingsSaved, toast } from "../lib/app.svelte";
  import { HEX } from "../lib/theme";
  import { api, inTauri, pickFolder, pickTextFile, saveTextFile } from "../lib/api";
  import { cycleMs, graceMs, termMs } from "../lib/fertility";
  import BabyOdds from "../components/BabyOdds.svelte";
  import { DEFAULT_PLUG_TYPES, HAPTICS_DISABLED, HOLE_TYPES, PLUG_TYPES, spsNewerText, spsTooNew } from "../lib/sps";
  import { FEATURES, FIXED, PARAM_INFO, PARAM_ORDER, REQUIRED, SYNC_ROLES, SYNC_ROLE_NAMES, SYNC_ROLE_TYPES, canKick, hasParam, syncLabel } from "../lib/params";
  import { humanDuration, week as weekOf } from "../lib/timeline";
  import { pregnancyFor } from "../lib/scope";
  import type { FoundShocker, HapticSettings, InstanceKind, ShockerAccount, ShockerRole, ShockerView, ShockerLink, LaborStart, MappingInfo, ResetKind, SafetySettings, Settings, VrNotices, VrTarget } from "../lib/types";
  import { INSTANCE_KINDS, OPEN_KINDS } from "../lib/safety";
  import { autoPrivacyReason, syncAutoPrivacy } from "../lib/autoPrivacy.svelte";

  // Chatbox events, in order, with their default text (keys and texts match pregsys-core/src/chatbox.rs).
  const CHAT_EVENTS = [
    { id: "started", label: "Pregnancy started", def: "🤰 A little one is on the way!" },
    { id: "paused", label: "Paused", def: "⏸️ Pregnancy paused (week {week})" },
    { id: "resumed", label: "Resumed", def: "▶️ Pregnancy resumed (week {week})" },
    { id: "stopped", label: "Pregnancy stopped", def: "Pregnancy stopped" },
    { id: "labor", label: "Labor started", def: "🤰 Labor has started!", off: true },
    { id: "waterBroke", label: "Water broke", def: "💦 Water broke!", off: true },
    { id: "born", label: "Baby born", def: "🍼 The baby is here!" },
    { id: "laid", label: "Eggs laid", def: "🥚 The eggs are laid!" },
    { id: "hatched", label: "Eggs hatched", def: "🐣 The eggs hatched!" },
    { id: "woohoo", label: "WooHoo", def: "💕 WooHoo!" },
    { id: "notPregnant", label: "Not pregnant this time", def: "Not pregnant this time" },
    { id: "achievement", label: "Achievement unlocked", def: "🏆 {achievement}" },
  ];
  // Your own background sets light or dark by itself, so picking a theme lets go of it.
  function setThemeMode(mode: Settings["theme"]["mode"]) {
    s.theme.mode = mode;
    s.theme.background = null;
    commit();
  }

  // Your own background starts from what's on screen now.
  function ownBackground() {
    const now = getComputedStyle(document.documentElement).getPropertyValue("--bg").trim();
    s.theme.background = s.theme.background || (HEX.test(now) ? now : s.theme.accent);
    commit();
  }

  // Your own accent color: Custom opens the picker (closes it again if open).
  let pickingColor = $state(false);
  function openCustom() {
    if (s.theme.customAccent && pickingColor) {
      pickingColor = false;
      return;
    }
    // Starts from the color you see now.
    if (!s.theme.customAccent) s.theme.accent = PALETTES.find((p) => p.id === s.theme.palette)?.color ?? s.theme.accent;
    s.theme.customAccent = true;
    pickingColor = true;
    commit();
  }

  // Palettes in src/app.css, with their accent color.
  const PALETTES = [
    { id: "strawberry", label: "Strawberry", color: "#f59ac0" },
    { id: "lavender", label: "Lavender", color: "#b39bff" },
    { id: "mint", label: "Mint", color: "#6fcfac" },
    { id: "peach", label: "Peach", color: "#ffad7a" },
    { id: "sky", label: "Sky", color: "#7fb8f5" },
  ];
  const LABOR_STARTS: { k: LaborStart; l: string; h: string }[] = [
    { k: "random", l: "Surprise", h: "Some day from week 37 to 42" },
    { k: "dueDate", l: "Due date", h: "Right on the due date" },
    { k: "manual", l: "When I say", h: "You start it (Home or the avatar's menu)" },
  ];
  const GRACE: [number | null, string][] = [[null, "Match pregnancy length"], [10, "10 min"], [60, "1 hour"], [360, "6 hours"], [1440, "1 day"]];
  const SHOW_FOR: [number, string][] = [[5, "5 s"], [8, "8 s"], [15, "15 s"], [30, "30 s"]];
  function withChatRows(x: Settings): Settings {
    // Empty texts show the default, typed out, so it can be edited.
    for (const ev of CHAT_EVENTS) {
      const m = (x.chatbox.messages[ev.id] ??= { on: !("off" in ev && ev.off), text: "" });
      if (!m.text.trim()) m.text = ev.def;
    }
    return x;
  }

  let s = $state<Settings>(withChatRows(structuredClone($state.snapshot(app.data!.settings)) as Settings));
  // Feel it.
  const h = $derived(s.haptics);
  const feelOn = $derived(h.ogb || h.controllers || h.pishock.on);
  /** The app never shocks harder than this (SHOCK_HARD_MAX in haptics.rs). */
  const SHOCK_HARD_MAX = 50;
  /** The most "Hold longer" adds (OGB_HOLD_MAX_MS in haptics.rs). */
  const OGB_HOLD_MAX_MS = 3000;
  const FEEL_WHAT: ["kicks" | "contractions" | "moments", string, string][] = [
    ["kicks", "💓 Kicks", "Stronger kicks feel stronger"],
    ["contractions", "🌊 Contractions", "A slow squeeze for each one"],
    ["moments", "✨ Big moments", "The water breaking and the birth"],
  ];
  const PI_WARNING =
    "You use a shocker at your own risk. Staying safe is up to you.\n\n" +
    "Pregnancy OSC is a fun app, not a safety device. It can send late, at the wrong time, or not at all, and it can break.\n\n" +
    "Follow your shocker's own safety guide (PiShock's or OpenShock's). Don't use one if you have a heart condition or a pacemaker, never on your chest, neck or head, and stop if anything hurts.\n\n" +
    "Set limits on the shocker's side too (a PiShock share code's limits, an OpenShock API token's limits): they hold whatever the app sends.";
  let pi = $state<ShockerAccount & { apikey: string; token: string }>({ username: "", apikey: "", hasKey: false, token: "", hasToken: false, openshockServer: "", shockers: [] });
  let found = $state<FoundShocker[] | null>(null);
  let newCode = $state("");
  let newName = $state("");
  let piMsg = $state("");
  let piBusy = $state(false);
  const LINKS: [ShockerLink, string, string][] = [
    ["piShockWeb", "PiShock", "over the internet"],
    ["piShockUsb", "PiShock USB", "hub plugged into this PC"],
    ["openShock", "OpenShock", "over the internet"],
  ];
  /** The shockers on the chosen connection. */
  const myShockers = $derived(pi.shockers.filter((x) => x.link === h.pishock.link));
  const ROLE_BITS: [keyof ShockerRole, string][] = [
    ["kicks", "Kicks"],
    ["contractions", "Contractions"],
    ["moments", "Big moments"],
  ];
  async function reloadPi() {
    const v = await api.getPishock();
    pi = { ...pi, ...v, apikey: "", token: "" };
  }
  reloadPi().catch(() => {});
  function pickLink(l: ShockerLink) {
    if (h.pishock.link === l) return;
    // A new connection: shocks stay off until armed again.
    api.armPishock(false).catch(errorToast);
    h.pishock.link = l;
    found = null;
    piMsg = "";
    commit();
  }
  async function saveLogin() {
    try {
      if (h.pishock.link === "piShockWeb") await api.savePishock({ username: pi.username, ...(pi.apikey.trim() ? { apikey: pi.apikey } : {}) });
      else await api.savePishock({ openshockServer: pi.openshockServer, ...(pi.token.trim() ? { openshockToken: pi.token } : {}) });
      await reloadPi();
      piMsg = "Saved.";
    } catch (e) {
      piMsg = `⚠️ ${e}`;
    }
  }
  async function findShockers() {
    piBusy = true;
    try {
      if (h.pishock.link === "openShock") await saveLogin();
      found = await api.findShockers(h.pishock.link);
      piMsg = found.length ? "" : "⚠️ No shockers found.";
    } catch (e) {
      piMsg = `⚠️ ${e}`;
    } finally {
      piBusy = false;
    }
  }
  async function addShocker(target: string, name: string) {
    try {
      await api.addShocker(h.pishock.link, target, name);
      await reloadPi();
      newCode = "";
      newName = "";
      piMsg = "Added. It vibrates only until you allow it to shock.";
    } catch (e) {
      piMsg = `⚠️ ${e}`;
    }
  }
  async function removeShocker(x: ShockerView) {
    if (!(await confirmAsk({ title: `Remove ${x.name}?`, text: "It stops getting anything from the app.", ok: "Remove" }))) return;
    await api.removeShocker(x.key).catch(errorToast);
    await reloadPi();
  }
  async function setRole(x: ShockerView, change: Partial<ShockerRole>) {
    if (change.shocks) {
      const yes = await confirmAsk({ title: `Let ${x.name} shock? ⚡`, text: "Only for the big moments ticked under Shocks, once you arm shocks, within the same limits as every shocker. Otherwise it vibrates.", ok: "Allow shocks", danger: true });
      if (!yes) return;
    }
    const role = { ...x.role, ...change };
    x.role = role;
    await api.updateShocker(x.key, null, role).catch(errorToast);
  }
  async function renameShocker(x: ShockerView, name: string) {
    if (!name.trim() || name.trim() === x.name) return;
    await api.updateShocker(x.key, name, null).catch(errorToast);
    await reloadPi();
  }
  async function togglePi(on: boolean) {
    if (on && !h.pishock.warned) {
      const yes = await confirmAsk({ title: "Before you use a shocker ⚠️", text: PI_WARNING, ok: "I understand", danger: true });
      if (!yes) {
        h.pishock.on = false;
        return;
      }
      h.pishock.warned = true;
    }
    if (!on) api.armPishock(false).catch(errorToast);
    commit();
  }
  const OGB_WARNING =
    "You use toys at your own risk. Staying safe is up to you.\n\n" +
    "Pregnancy OSC is a fun app, not a safety device. It can send late, at the wrong time, or not at all, and it can break. A toy can keep going if OGB or VRChat stops answering.\n\n" +
    "Set the strength and limits in OGB too, and keep a way to stop your toys close by.";
  async function toggleOgb(on: boolean) {
    if (on && !h.ogbWarned) {
      const yes = await confirmAsk({ title: "Before you use toys ⚠️", text: OGB_WARNING, ok: "I understand", danger: true });
      if (!yes) {
        h.ogb = false;
        return;
      }
      h.ogbWarned = true;
    }
    commit();
  }
  async function testPi(x: ShockerView, op: "vibrate" | "beep" | "shock") {
    if (op === "shock") {
      const yes = await confirmAsk({
        title: `Test shock on ${x.name}? ⚡`,
        text: `One shock at ${Math.min(h.pishock.shockMax, SHOCK_HARD_MAX)} intensity for 1 second, right now.

It counts toward the limits (one a minute, 10 an hour).`,
        ok: "Shock now",
        danger: true,
      });
      if (!yes) return;
    }
    piBusy = true;
    try {
      piMsg = `✅ ${await api.testPishock(x.key, op)}`;
    } catch (e) {
      piMsg = `⚠️ ${e}`;
    } finally {
      piBusy = false;
    }
  }
  async function armShocks(on: boolean) {
    if (on) {
      const yes = await confirmAsk({
        title: "Arm shocks? ⚡",
        text:
          `Shocks only on the big moments you ticked, at ${h.pishock.shockMax} intensity (never over ${SHOCK_HARD_MAX}), always 1 second, at most one a minute and ${10} an hour.\n\n` +
          "They stay armed until the app closes. VRChat's Safe Mode (the panic button) disarms them.\n\n" +
          "You're responsible for staying safe. The app can fail.",
        ok: "Arm shocks",
        danger: true,
      });
      if (!yes) return;
    }
    await api.armPishock(on).catch(errorToast);
  }
  // Changed from outside (the header's 🙈 Private pill, Troubleshooting's fixes): follow them, so a later save doesn't undo them.
  $effect(() => {
    const d = app.data?.settings;
    const on = !!d?.privacyMode;
    const outside = { partnersOnly: !!d?.partnersOnly, readLogs: !!d?.readLogs, logDir: d?.logDir ?? null };
    untrack(() => {
      if (s.privacyMode !== on) s.privacyMode = on;
      if (!!s.partnersOnly !== outside.partnersOnly) s.partnersOnly = outside.partnersOnly;
      if (s.readLogs !== outside.readLogs) s.readLogs = outside.readLogs;
      if ((s.logDir ?? null) !== outside.logDir) s.logDir = outside.logDir;
    });
  });
  // Your own background sets light or dark, so no theme button is in charge and none looks picked.
  const ownBackgroundOn = $derived(!!s.theme.customAccent && !!s.theme.background && s.theme.mode !== "black");
  let mapInfo = $state<MappingInfo | null>(null);
  /** The avatar you're wearing (for "this avatar can't show …" hints). */
  const worn = $derived(app.data?.currentAvatarId ? app.data.avatars[app.data.currentAvatarId] : null);
  /** The worn avatar has been checked and lacks this parameter. */
  const lacks = (key: string) => hasParam(mapInfo?.mapping, worn, key) === false;

  function setSync(name: string, value: number) {
    if (!Number.isFinite(value)) return;
    app.data!.syncValues = { ...app.data!.syncValues, [name]: value };
    api.setSyncValue(name, value).catch(errorToast);
  }
  let names = $state<Record<string, string>>({});
  type SyncRow = MappingInfo["mapping"]["sync"][number];
  let syncList = $state<SyncRow[]>([]);
  let timer: ReturnType<typeof setTimeout> | null = null;

  async function loadMapping() {
    try {
      mapInfo = await api.getMapping();
      names = Object.fromEntries(Object.entries(mapInfo.mapping.parameters).map(([k, v]) => [k, v.name]));
      syncList = structuredClone($state.snapshot(mapInfo.mapping.sync ?? []));
    } catch (e) {
      errorToast(e);
    }
  }
  onMount(loadMapping);

  let updating = $state<"" | "checking" | "installing">("");
  async function checkNow() {
    updating = "checking";
    try {
      const { update, betaOver } = await checkForUpdate();
      if (betaOver) s.betaUpdates = false;
      if (betaOver) toast("No beta right now", "Betas are off again. Turn them on when the next one is out.", "info");
      else if (!update) toast("You're up to date 💕", `Version ${app.version} is the newest.`, "success");
    } catch (e) {
      errorToast(e);
    }
    updating = "";
  }
  // Betas: turning them on looks for one right away (and turns off again if there's none).
  async function betasChanged() {
    app.update = null;
    commit(true);
    if (s.betaUpdates) {
      await new Promise((r) => setTimeout(r, 300));
      await checkNow();
    }
  }
  async function installNow() {
    const u = app.update;
    if (!u) return;
    const yes = await confirmAsk({ title: `Update to ${u.version}?`, text: "The app closes, updates, and opens again. Your data stays.", ok: "Update" });
    if (!yes) return;
    updating = "installing";
    try {
      await api.installUpdate();
    } catch (e) {
      errorToast(e);
    }
    updating = "";
  }

  // "Set height now": SteamVR measures your headset (see steamvr/posture.rs).
  let settingHeight = $state(false);
  async function measureHeight() {
    settingHeight = true;
    await setHeightNow();
    settingHeight = false;
  }

  // Notifications > In VR. Where they go mirrors VrNotices::targets (model.rs):
  // every overlay tool that's on and running, else SteamVR as the fallback.
  const VR_APP_NAMES: Record<VrTarget, string> = { xsoverlay: "XSOverlay", ovrToolkit: "OVR Toolkit", steamvr: "SteamVR" };
  const vn = $derived<VrNotices>(s.vrNotices ?? { xsoverlay: true, ovrToolkit: true, steamvr: false });
  const vrTargets = $derived.by(() => {
    const out: VrTarget[] = [];
    if (vn.xsoverlay && status?.xsoverlayRunning) out.push("xsoverlay");
    if (vn.ovrToolkit && status?.ovrToolkitRunning) out.push("ovrToolkit");
    if (!out.length && vn.steamvr && status?.steamvrRunning) out.push("steamvr");
    return out;
  });
  function setNotices(key: keyof VrNotices, on: boolean) {
    s.vrNotices = { ...vn, [key]: on };
    commit();
  }
  let testingNotice = $state(false);
  async function testNotice() {
    testingNotice = true;
    try {
      const sent = await api.testNotice();
      toast("Test sent", `To ${sent.join(" and ")}.`);
    } catch (e) {
      // Usually just "nothing's running", not an error.
      toast("No test sent", e instanceof Error ? e.message : String(e));
    } finally {
      testingNotice = false;
    }
  }

  let portError = $state("");
  // A blank or out-of-range port would be rejected by the app, so check it first.
  function commitPorts() {
    const ok = (n: unknown) => Number.isInteger(n) && (n as number) >= 1 && (n as number) <= 65535;
    if (!ok(s.osc.sendPort) || !ok(s.osc.recvPort)) portError = "Ports are whole numbers from 1 to 65535.";
    else if (s.osc.sendPort === s.osc.recvPort) portError = "Send and listen ports can't be the same.";
    else {
      portError = "";
      commit(true);
    }
  }

  // Settings > Safety (older saves have none yet: the defaults, as in safety.rs).
  const safety = $derived<SafetySettings>(s.safety ?? { hideBellyIn: [...OPEN_KINDS], laborWaitsIn: [...OPEN_KINDS], hideInSafeMode: true });
  function setSafeMode(on: boolean) {
    s.safety = { ...safety, hideInSafeMode: on };
    commit();
  }
  async function toggleKind(list: "hideBellyIn" | "laborWaitsIn", k: InstanceKind) {
    const cur = { ...safety, [list]: [...safety[list]] };
    const on = cur[list].includes(k);
    if (on && list === "laborWaitsIn" && OPEN_KINDS.includes(k)) {
      const name = INSTANCE_KINDS.find((x) => x.k === k)?.l;
      const yes = await confirmAsk({
        title: `Allow labor in ${name} instances?`,
        text: "Anyone can join these. Some avatars' labor and birth effects aren't right for a public crowd, and could break VRChat's rules. Only allow this if you know what your avatar shows.",
        ok: "Allow labor",
        danger: true,
      });
      if (!yes) return;
    }
    cur[list] = on ? cur[list].filter((x) => x !== k) : [...cur[list], k];
    s.safety = cur;
    commit();
  }

  // "Only my partners" with nobody added: nothing can count.
  const noPartners = $derived(!!s.partnersOnly && !app.data?.myPartners?.length);

  function commit(now = false) {
    app.data!.settings = structuredClone($state.snapshot(s)) as Settings;
    // One waiting save at a time: a newer one replaces it.
    if (timer) clearTimeout(timer);
    else settingsChanged();
    const run = async () => {
      timer = null;
      try {
        const note = await api.saveSettings($state.snapshot(s) as Settings);
        if (note) toast("Start with SteamVR", note, "info", 12000);
      } catch (e) {
        errorToast(e);
        s = structuredClone($state.snapshot(app.data!.settings)) as Settings;
      } finally {
        settingsSaved();
      }
    };
    if (now) run();
    else timer = setTimeout(run, 400);
  }

  let savedKicks = $state<unknown>(null);
  const kicksChanged = $derived(!!mapInfo && JSON.stringify($state.snapshot(mapInfo.mapping.kicks)) !== JSON.stringify(savedKicks));
  $effect(() => {
    if (mapInfo && savedKicks === null) savedKicks = structuredClone($state.snapshot(mapInfo.mapping.kicks));
  });

  const namesChanged = $derived(
    !!mapInfo &&
      (Object.entries(names).some(([k, v]) => (mapInfo!.mapping.parameters[k]?.name ?? "") !== v) ||
        JSON.stringify(syncList) !== JSON.stringify(mapInfo.mapping.sync ?? []) ||
        kicksChanged),
  );

  /** App parameter names (current, backups, and per-avatar ones) that Sync must not use. */
  const protectedNames = $derived.by(() => {
    const out = new Map<string, string>();
    if (!mapInfo) return out;
    for (const [k, def] of Object.entries(mapInfo.mapping.parameters)) {
      const label = PARAM_INFO[k]?.label ?? k;
      for (const n of [names[k] ?? def.name, def.name, ...(def.aliases ?? [])]) if (n?.trim()) out.set(n.trim(), label);
    }
    for (const a of Object.values(app.data?.avatars ?? {})) {
      for (const [k, n] of Object.entries(a.paramNames ?? {})) if (n?.trim()) out.set(n.trim(), `${PARAM_INFO[k]?.label ?? k} on ${a.name ?? "an avatar"}`);
    }
    return out;
  });

  function clash(row: SyncRow): string | null {
    const label = protectedNames.get(row.name.trim());
    return label ? `This is an app parameter (${label}). The app already handles it, so it can't be synced.` : null;
  }

  const anyClash = $derived(syncList.some((r) => clash(r)));

  function addSync() {
    syncList.push({ name: "Pregnancy/", type: "bool" });
  }

  function removeSync(i: number) {
    syncList.splice(i, 1);
  }

  /** What the app last saw in-game for a sync parameter. */
  function remembered(row: SyncRow): string {
    const v = app.data?.syncValues?.[row.name];
    if (v == null) return "not seen yet";
    if (row.type === "bool") return v > 0.5 ? "on" : "off";
    return row.type === "int" ? String(Math.round(v)) : v.toFixed(2);
  }

  async function saveNames() {
    if (!mapInfo) return;
    if (anyClash) {
      toast("Can't save yet", "A Sync entry uses an app parameter's name. Remove or rename it.", "error");
      return;
    }
    if (!names.stage?.trim()) {
      toast("Belly size needs a name", "It's the one parameter the app can't work without.", "error");
      return;
    }
    const m = $state.snapshot(mapInfo.mapping) as MappingInfo["mapping"];
    for (const [k, v] of Object.entries(names)) if (m.parameters[k]) m.parameters[k].name = v.trim();
    // Keep built-in rows (an empty name goes back to the default), then your own with a
    // real name, and no duplicates.
    const rows = ($state.snapshot(syncList) as SyncRow[]).map((x) => ({ ...x, name: x.name.trim() }));
    const seen = new Set(rows.filter((x) => x.role).map((x) => x.name));
    m.sync = rows.filter((x) => x.role || (x.name && x.name !== "Pregnancy/" && !seen.has(x.name) && seen.add(x.name)));
    try {
      await api.saveMapping(m);
      savedKicks = null;
      await loadMapping();
      toast("Parameters saved", "The link to VRChat restarts with the new names.", "success");
    } catch (e) {
      errorToast(e);
    }
  }

  async function resetNames() {
    if (await confirmAsk({ title: "Reset parameters?", text: "App parameter names and the sync list go back to the defaults. Per-avatar names stay.", ok: "Reset" })) {
      await api.resetMapping();
      await loadMapping();
    }
  }

  const RESETS: { kind: ResetKind; emoji: string; label: string; text: string }[] = [
    { kind: "avatars", emoji: "🎭", label: "Avatars", text: "Your avatar list and each avatar's settings, links and sockets are removed. Avatars come back when you wear them." },
    { kind: "pregnancies", emoji: "🤰", label: "Pregnancies", text: "Every pregnancy, waiting period, reveal, journal entry and keepsake is removed." },
    { kind: "partners", emoji: "💞", label: "Partners & WooHoos", text: "Your WooHoo history, who you've been with, and remembered species are removed. Pregnancies keep their partner." },
    { kind: "achievements", emoji: "🏆", label: "Achievements", text: "All achievements lock again. Ones you still qualify for unlock again in a moment." },
    { kind: "settings", emoji: "⚙️", label: "Settings", text: "Every setting goes back to its default. Your data stays." },
    { kind: "everything", emoji: "🧨", label: "Everything", text: "The whole app goes back to how it was when installed: data, settings and parameter names." },
  ];

  async function reset(r: (typeof RESETS)[number]) {
    const ok = await confirmAsk({ title: r.kind === "everything" ? "Factory reset?" : `Reset ${r.label.toLowerCase()}?`, text: r.text, ok: "Reset", danger: true });
    if (!ok) return;
    try {
      await api.resetData(r.kind);
      toast(r.kind === "everything" ? "Fresh start 🌱" : `${r.label} reset`, undefined, "success");
    } catch (e) {
      errorToast(e);
    }
  }

  async function newCycle() {
    if (await confirmAsk({ title: "Start a new cycle today?", text: "Today becomes day 1 of your cycle.", ok: "Start new cycle" })) {
      await api.restartCycle();
      toast("New cycle started 🌸", undefined, "success");
    }
  }

  async function chooseLogDir() {
    const dir = await pickFolder();
    if (dir) {
      s.logDir = dir;
      commit(true);
    }
  }

  async function exportBackup() {
    try {
      if (await saveTextFile(`pregnancy-osc-backup-${new Date().toISOString().slice(0, 10)}.json`, await api.exportBackup())) toast("Backup saved", undefined, "success");
    } catch (e) {
      errorToast(e);
    }
  }

  async function importBackup() {
    const json = await pickTextFile();
    if (!json) return;
    if (!(await confirmAsk({ title: "Restore this backup?", text: "Everything is replaced with the backup. A copy of what you have now is kept in the backups folder.", ok: "Restore", danger: true }))) return;
    try {
      await api.importBackup(json);
      s = structuredClone($state.snapshot(app.data!.settings)) as Settings;
      toast("Backup restored", undefined, "success");
    } catch (e) {
      errorToast(e);
    }
  }

  async function quit() {
    if (await confirmAsk({ title: "Quit Pregnancy OSC?", text: "Your avatar's belly stays where it is and its own counter carries on.", ok: "Quit" })) api.quitApp();
  }

  /** "20:00" from minutes after midnight, and back. */
  const toTime = (m: number) => `${String(Math.floor(m / 60)).padStart(2, "0")}:${String(m % 60).padStart(2, "0")}`;
  const fromTime = (t: string) => {
    const [h, m] = t.split(":").map(Number);
    return Number.isFinite(h) && Number.isFinite(m) ? h * 60 + m : null;
  };
  function setHours(on: boolean) {
    s.fertileHours = on ? { startMin: 20 * 60, endMin: 23 * 60 } : null;
    commit();
  }
  function setHour(which: "startMin" | "endMin", t: string) {
    const m = fromTime(t);
    if (m == null || !s.fertileHours) return;
    s.fertileHours = { ...s.fertileHours, [which]: m };
    commit();
  }

  const PEAKS = [
    { v: 0.3, label: "Realistic", hint: "about 30%" },
    { v: 0.6, label: "Playful", hint: "about 60%" },
    { v: 0.9, label: "Very likely", hint: "about 90%" },
  ];
  const status = $derived(app.status);

  // Settings > Help the app: VRChat requests worth a vote (ids match `VOTES` in updates.rs).
  const VOTES = [
    { id: "contact-log", title: "Logs should report more Contact Info", why: "The app would know for sure who a WooHoo was with, instead of guessing from who's in the instance." },
  ];

  // The search box: cards without the words hide, the rest open up.
  const filter = $state<SectionFilter>({ q: "", hits: {} });
  setContext(FILTER_KEY, filter);
  const searching = $derived(!!filter.q.trim());
  const noHits = $derived(searching && !Object.values(filter.hits).some(Boolean));
  // Some Linux desktops have no tray (the browser preview pretends there is one).
  const trayOk = $derived(!inTauri || (status?.trayAvailable ?? true));

  // What the status line looks like now (or with example values when not pregnant).
  const statusPreview = $derived.by(() => {
    const p = app.data ? pregnancyFor(app.data, app.data.currentAvatarId) : undefined;
    const wk = p ? Math.floor(weekOf(p.timeline, app.now)) : 12;
    const partner = p ? shownName(app.data, p.partner.name, p.partner.userId) : "Alex";
    const text = s.chatbox.statusText.trim() || "🤰 Week {week} of 40";
    let out = text.replaceAll("{week}", String(wk)).replaceAll("{partner}", partner ?? "Unknown").replaceAll("{name}", p?.name ?? "").replaceAll("{babies}", "?");
    if (s.chatbox.statusPartner && !text.includes("{partner}")) out += ` · 💕 ${partner ?? "Unknown"}`;
    return out.trim();
  });


  // Privacy mode on by itself (a recording app is running).
  const autoNow = $derived(autoPrivacyReason());
</script>

{#snippet param(k: string, feature: string | null)}
  {@const def = mapInfo!.mapping.parameters[k]}
  <div class="param">
    <div class="ptop">
      <strong>{PARAM_INFO[k]?.label ?? k}</strong>
      {#if feature}<span class="muted small">for {feature}</span>{/if}
      <span class="grow"></span>
      <span class="pill">{FIXED.includes(k) ? "fixed · " : ""}{def.type}{def.synced ? " · synced" : " · local"}</span>
    </div>
    <span class="muted small">{PARAM_INFO[k]?.text ?? ""}</span>
    {#if FIXED.includes(k)}
      <code class="fixed">{def.name}</code>
    {:else}
      <input bind:value={names[k]} placeholder="(off)" aria-label="{PARAM_INFO[k]?.label ?? k} name" />
    {/if}
  </div>
{/snippet}

{#snippet cantShow(what: string, param: string)}
  <span class="small cant">⚠️ The avatar you're wearing can't show {what} (no {param} parameter). <button class="link-inline" onclick={() => (app.view = "avatars")}>Check it</button> · <button class="link-inline" onclick={() => api.openSystemPage("get").catch(errorToast)}>Get the newest Preg Sys</button></span>
{/snippet}

<div class="page">
  <input class="search" type="search" bind:value={filter.q} placeholder="🔍 Search settings" aria-label="Search settings" />
  {#if noHits}<p class="muted small center">Nothing in Settings matches "{filter.q.trim()}".</p>{/if}
  <h3 class="cat" hidden={searching}>In VRChat</h3>
  <Section id="vrchat" title="🔗 VRChat" open>
    {#snippet extra()}{#if status}<span class="pill" class:ok={status.oscActive} class:off={!status.oscActive}>{status.oscActive ? "linked" : "not linked"}</span>{/if}{/snippet}
    <Toggle bind:checked={s.osc.enabled} label="Control my avatar's belly" hint="Overrides the avatar's own counter while the app runs" onchange={() => commit(true)} />
    <div class="field">
      <strong>Connection</strong>
      <div class="segmented">
        <button class:on={s.osc.useOscquery} onclick={() => { s.osc.useOscquery = true; commit(true); }}>Find automatically</button>
        <button class:on={!s.osc.useOscquery} onclick={() => { s.osc.useOscquery = false; commit(true); }}>Fixed ports</button>
      </div>
      <span class="hint">{s.osc.useOscquery ? "Recommended. Finds VRChat by itself." : "Only if you use an OSC router."}</span>
    </div>
    {#if !s.osc.useOscquery}
      <div class="row">
        <label class="field grow">Send port<input type="number" min="1" max="65535" bind:value={s.osc.sendPort} onchange={commitPorts} /></label>
        <label class="field grow">Listen port<input type="number" min="1" max="65535" bind:value={s.osc.recvPort} onchange={commitPorts} /></label>
      </div>
      {#if portError}<span class="small err">{portError}</span>{/if}
    {/if}
    {#if status}
      <details class="details">
        <summary>Connection details</summary>
        <LinkInfo {status} hint={false} />
      </details>
      <LinkInfo {status} list={false} />
      {#if status.note}<span class="muted small">{status.note}</span>{/if}
    {/if}
  </Section>

  {#if mapInfo?.mapping.sync.length}
    <Section id="follow" title="🔁 Follow you">
      <p class="muted small">Your avatar's own toggles, carried onto every avatar you wear. Change them here or in-game.</p>
      {#each mapInfo.mapping.sync as sp (sp.name)}
        {@const v = app.data?.syncValues?.[sp.name]}
        {@const missing = worn?.params.length ? !worn.params.includes(sp.name) : false}
        {#if sp.type === "bool"}
          <Toggle checked={(v ?? 0) > 0.5} label={syncLabel(sp)} hint={missing ? "Not on the avatar you're wearing" : ""} onchange={(on) => setSync(sp.name, on ? 1 : 0)} />
        {:else}
          <label class="field">{syncLabel(sp)}
            <input type="number" step={sp.type === "int" ? 1 : 0.01} value={v ?? ""} placeholder="not set yet"
              onchange={(e) => { const n = (e.target as HTMLInputElement).valueAsNumber; setSync(sp.name, sp.type === "int" ? Math.round(n) : n); }} />
            {#if missing}<span class="hint">Not on the avatar you're wearing</span>{/if}
          </label>
        {/if}
      {/each}
      <span class="hint">Add or rename these under Advanced > Follow you (Sync).</span>
    </Section>
  {/if}

  <Section id="safety" title="🛡️ Safety">
    {#snippet extra()}<span class="pill" class:ok={safety.hideBellyIn.length > 0} class:off={safety.hideBellyIn.length === 0}>{safety.hideBellyIn.includes("public") ? "public: hidden" : "off in public"}</span>{/snippet}
    <span class="muted small">Based on the instance you're in. Nothing you set is changed: leave and everything is back as it was. {status?.instanceKind ? `You're in a ${INSTANCE_KINDS.find((x) => x.k === status?.instanceKind)?.l} instance now.` : ""}</span>
    {#if !s.readLogs}<span class="small cant">⚠️ Needs log reading (Logs and pictures): without it the app can't tell which instance you're in.</span>{/if}
    <div class="field">
      <strong>🙈 Hide the belly in</strong>
      <div class="kinds">
        {#each INSTANCE_KINDS as o}
          <button class:on={safety.hideBellyIn.includes(o.k)} onclick={() => toggleKind("hideBellyIn", o.k)}>{o.l}</button>
        {/each}
      </div>
      <span class="hint">Your Hide Belly isn't changed: back in another instance, your belly is shown (or hidden) just as you left it. Home's <strong>Show here</strong> shows it anyway, until you leave.</span>
    </div>
    <Toggle checked={safety.hideInSafeMode !== false} label="Hide the belly in VRChat's Safe Mode" hint="The panic button, even while loading. It turns Hide Belly on, so your belly stays hidden after Safe Mode too, until you tap Show on Home (or turn Hide Belly off in-game)." onchange={setSafeMode} />
    <div class="field">
      <strong>🍼 Labor waits in</strong>
      <div class="kinds">
        {#each INSTANCE_KINDS as o}
          <button class:on={safety.laborWaitsIn.includes(o.k)} onclick={() => toggleKind("laborWaitsIn", o.k)}>{o.l}</button>
        {/each}
      </div>
      <span class="hint">Labor doesn't start here (not even when induced, or from a WooHoo), and labor already going pauses until you leave.</span>
    </div>
  </Section>

  <Section id="chatbox" title="💬 Chatbox">
    {#snippet extra()}<span class="pill" class:ok={s.chatbox.enabled} class:off={!s.chatbox.enabled}>{s.chatbox.enabled ? "on" : "off"}</span>{/snippet}
    <Toggle bind:checked={s.chatbox.enabled} label="Use my chatbox" hint="Everyone near you can see it. Other chatbox apps may take turns with it." onchange={() => commit()} />
    {#if s.chatbox.enabled}
      <div class="out" class:on={s.chatbox.status}>
      <Toggle bind:checked={s.chatbox.status} label="📊 Always show pregnancy status" hint="While you're pregnant" onchange={() => commit()} />
      {#if s.chatbox.status}
        <label class="field">Status text
          <input bind:value={s.chatbox.statusText} maxlength="144" placeholder="🤰 Week {'{week}'} of 40" oninput={() => commit()} />
        </label>
        <Toggle bind:checked={s.chatbox.statusPartner} label="Show the other parent in status" onchange={() => commit()} />
        <Toggle checked={!s.chatbox.statusWhenHidden} label="Hide the status while my belly is hidden" hint="Hide Belly, or hidden in this instance (Safety)" onchange={(v) => { s.chatbox.statusWhenHidden = !v; commit(); }} />
        <div class="chat-preview" aria-label="Preview">{statusPreview}</div>
      {/if}
      </div>
      <div class="out on">
      <strong class="out-title">🔔 Event messages</strong>
      <div class="field">
        <strong>Show each message for</strong>
        <div class="segmented">
          {#each SHOW_FOR as [v, l]}
            <button class:on={s.chatbox.showSeconds === v} onclick={() => { s.chatbox.showSeconds = v; commit(); }}>{l}</button>
          {/each}
        </div>
      </div>
      <Toggle bind:checked={s.chatbox.sound} label="Play the chatbox sound" hint="For event messages only" onchange={() => commit()} />
      <div class="chat-events">
        {#each CHAT_EVENTS as ev (ev.id)}
          {@const m = s.chatbox.messages[ev.id]}
          <label class="chat-ev" class:off={!m.on}>
            <input type="checkbox" bind:checked={m.on} onchange={() => commit()} />
            <span>{ev.label}</span>
          </label>
          <input class="chat-text" bind:value={m.text} disabled={!m.on} maxlength="144" placeholder={ev.def} aria-label="{ev.label} message" oninput={() => commit()} onblur={() => { if (!m.text.trim()) { m.text = ev.def; commit(); } }} />
        {/each}
      </div>
      <span class="muted small">Use {"{week}"}, {"{babies}"}, {"{partner}"}, {"{name}"} or {"{achievement}"} in any text. Clear one to get its default back.</span>
      </div>
    {/if}
  </Section>

  <Section id="woohoos" title="💕 Detecting WooHoos">
    {#snippet extra()}{#if noPartners}<span class="pill warn">no partners</span>{/if}<span class="pill" class:ok={s.sps.enabled || s.sps.plugs} class:off={!s.sps.enabled && !s.sps.plugs}>{s.sps.enabled || s.sps.plugs ? "on" : "off"}</span>{/snippet}
    <div class="out" class:on={s.partnersOnly}>
      <Toggle bind:checked={s.partnersOnly} disabled={!s.readLogs && !s.partnersOnly} label="💞 Only my partners" hint={s.readLogs ? "A WooHoo only starts a pregnancy (or a wait to find out) with someone under 💞 My partners on the Partners tab. Others still go in your history." : "Needs log reading (Logs and pictures)"} onchange={() => commit()} />
      {#if noPartners}
        <span class="small warn-text">⚠️ You have no 💞 partners yet, so no WooHoo can start a pregnancy. <button class="link-inline" onclick={() => (app.view = "partners")}>Add one on the Partners tab</button></span>
      {/if}
    </div>

    <div class="out" class:on={s.sps.enabled}>
      <Toggle bind:checked={s.sps.enabled} label="🕳️ SPS sockets" hint="Something from another player inside a socket for long enough (like OSC Goes Brrr reads)" onchange={() => commit()} />
      {#if s.sps.enabled}
        <div class="field">
          <strong>Hole types that count</strong>
          <span class="hint">For every avatar. Sockets get their type from their name.</span>
          <div class="choices two">
            {#each HOLE_TYPES as h}
              <button class="opt" class:on={s.sps.types[h.id]} onclick={() => { s.sps.types[h.id] = !s.sps.types[h.id]; commit(); }} aria-pressed={s.sps.types[h.id]}>
                <strong>{h.emoji} {h.label} {s.sps.types[h.id] ? "✓" : ""}</strong><span>{h.hint}</span>
              </button>
            {/each}
          </div>
        </div>
        {#if status?.vrchatRunning}
          {#if !status.spsFound?.length}
            <span class="muted small">{worn?.params.includes(HAPTICS_DISABLED) ? "VRCFury's haptics were off when the avatar you're wearing was uploaded, so its sockets and plugs can't be read. Turn on Tools > VRCFury > Settings > Enable SPS Haptics in Unity and upload again." : "No SPS sockets found on the avatar you're wearing. Sockets need VRCFury haptics turned on."}</span>
          {:else}
            <div class="step">
              <strong class="small">Sockets on the avatar you're wearing</strong>
              {#each status.spsLive as live (live.name)}
                {@const ht = HOLE_TYPES.find((h) => h.id === live.holeType)}
                <div class="socket">
                  <span class="row grow small">
                    <span>{live.name}</span>
                    <span class="pill" class:ok={live.counts} class:off={!live.counts} title={live.counts ? "Counts" : "Doesn't count"}>{ht?.emoji} {ht?.label}</span>
                  </span>
                  <div class="meter" title="How deep right now"><div style="width:{Math.round(live.value * 100)}%" class:over={live.value >= s.sps.depth && live.counts}></div><span class="line" style="left:{s.sps.depth * 100}%"></span></div>
                </div>
              {/each}
              <span class="hint">Change a socket's type, or pick sockets for one avatar, on its page under Avatars.</span>
            </div>
          {/if}
        {/if}
      {/if}
    </div>

    <div class="out" class:on={s.sps.plugs}>
      <Toggle bind:checked={s.sps.plugs} label="🍆 SPS plugs" hint="Your own plug inside someone for long enough counts as a WooHoo too, so it can get you pregnant." onchange={() => commit()} />
      {#if s.sps.plugs}
        <div class="field">
          <strong>Plug types that count</strong>
          <span class="hint">For every avatar. Your own plugs get their type from their name; plain names count as body. Also which plugs wake the baby when giving.</span>
          <div class="choices three">
            {#each PLUG_TYPES as t}
              {@const on = (s.sps.plugTypes ?? DEFAULT_PLUG_TYPES)[t.id]}
              <button class="opt" class:on onclick={() => { s.sps.plugTypes = { ...(s.sps.plugTypes ?? DEFAULT_PLUG_TYPES), [t.id]: !on }; commit(); }} aria-pressed={on}>
                <strong>{t.emoji} {t.label} {on ? "✓" : ""}</strong><span>{t.hint}</span>
              </button>
            {/each}
          </div>
        </div>
        {#if status?.vrchatRunning}
          {#if !status.spsPlugs?.length}
            <span class="muted small">No SPS plugs found on the avatar you're wearing.</span>
          {:else}
            <div class="step">
              <strong class="small">Plugs on the avatar you're wearing</strong>
              {#each status.spsPlugs as plug (plug.name)}
                {@const pt = PLUG_TYPES.find((t) => t.id === plug.plugType)}
                <div class="socket">
                  <span class="row grow small">
                    <span>{plug.name}</span>
                    <span class="pill" class:ok={plug.counts} class:off={!plug.counts} title={plug.counts ? "Counts" : "Doesn't count"}>{pt?.emoji} {pt?.label}</span>
                  </span>
                  <div class="meter" title="How deep right now"><div style="width:{Math.round(plug.value * 100)}%" class:over={plug.value >= s.sps.depth && plug.counts}></div><span class="line" style="left:{s.sps.depth * 100}%"></span></div>
                </div>
              {/each}
              <span class="hint">Change a plug's type on its avatar's page under Avatars.</span>
            </div>
          {/if}
        {/if}
      {/if}
    </div>

    {#if s.sps.enabled || s.sps.plugs}
      <div class="out on">
        <strong class="out-title">⏱️ When it counts</strong>
        {#if worn && spsTooNew(worn.params)}
          <span class="small cant">⚠️ The avatar you're wearing uses {spsNewerText(worn.params)}, so WooHoo detection may not work. Check Updates below for a newer app.</span>
        {/if}
        {#if !status?.vrchatRunning}
          <span class="muted small">Open VRChat to see the {s.sps.enabled && s.sps.plugs ? "sockets and plugs" : s.sps.enabled ? "sockets" : "plugs"} on your avatar.</span>
        {:else if (status.spsProgress ?? 0) > 0}
          <span class="small">💕 {status.spsProgress >= 1 ? "Counted as a WooHoo this session" : `${Math.round(status.spsProgress * 100)}% of the way to a WooHoo`}</span>
        {/if}
        <label class="field">How deep counts: {Math.round(s.sps.depth * 100)}%
          <input type="range" min="0.05" max="0.95" step="0.05" bind:value={s.sps.depth} oninput={() => commit()} />
          <span class="hint">The line on each meter.</span>
        </label>
        <label class="field">How long: {s.sps.seconds} seconds in total
          <input type="range" min="5" max="180" step="5" bind:value={s.sps.seconds} oninput={() => commit()} />
          <span class="hint">Breaks count too, as long as the session keeps going. Your own touches never count.</span>
        </label>
        <label class="field">Session ends after {Math.round(s.sps.gapSeconds / 60 * 10) / 10} min of quiet
          <input type="range" min="30" max="900" step="30" bind:value={s.sps.gapSeconds} oninput={() => commit()} />
          <span class="hint">Only one WooHoo per session.</span>
        </label>
      </div>
    {/if}
  </Section>

  <Section id="partners" title="🔍 Logs and pictures">
    <Toggle bind:checked={s.readLogs} label="Read VRChat logs" hint="To guess who you were with and name your avatars. On this computer only, never uploaded." onchange={() => commit(true)} />
    {#if s.readLogs}
      <div class="field">
        <strong>Log folder</strong>
        <div class="segmented">
          <button class:on={!s.logDir} onclick={() => { if (s.logDir) { s.logDir = null; commit(true); } }}>Find automatically</button>
          <button class:on={!!s.logDir} disabled={!inTauri} onclick={chooseLogDir}>Choose folder…</button>
        </div>
        {#if s.logDir}
          <span class="hint path">{s.logDir}</span>
        {:else if status?.logDir}
          <span class="hint path">Found: {status.logDir}</span>
        {:else}
          <span class="hint">Not found yet. Start VRChat once, or choose the folder.</span>
        {/if}
      </div>
    {/if}
    <Toggle bind:checked={s.showPictures} label="Show VRChat pictures" hint="Profile pictures and avatar thumbnails from public vrchat.com pages. No login needed." onchange={() => commit()} />
  </Section>

  <h3 class="cat" hidden={searching}>Pregnancy</h3>
  <Section id="fertility" title="🌸 Fertility">
    {#snippet extra()}<span class="pill" class:ok={s.fertility} class:off={!s.fertility}>{s.fertility ? "cycle on" : "off"}</span>{/snippet}
    <Toggle bind:checked={s.fertility} label="Fertility cycle and grace period" hint="Off: a pregnancy starts the moment you WooHoo" onchange={() => commit()} />
    {#if s.fertility}
      <div class="out on">
      <strong class="out-title">🌸 When you're fertile</strong>
      <div class="field">
        <div class="segmented">
          <button class:on={!s.fertileHours} onclick={() => { if (s.fertileHours) setHours(false); }}>A cycle</button>
          <button class:on={!!s.fertileHours} onclick={() => { if (!s.fertileHours) setHours(true); }}>Set hours</button>
        </div>
        {#if s.fertileHours}
          <div class="row hours">
            <label class="field grow">From<input type="time" value={toTime(s.fertileHours.startMin)} onchange={(e) => setHour("startMin", e.currentTarget.value)} /></label>
            <label class="field grow">To<input type="time" value={toTime(s.fertileHours.endMin)} onchange={(e) => setHour("endMin", e.currentTarget.value)} /></label>
          </div>
          <span class="hint">Fertile every day between these times (your PC's clock), strongest in the middle. The rest of the day the chance is low.</span>
        {:else}
          <span class="hint">A cycle lasts 1/10 of the pregnancy length you picked last ({humanDuration(cycleMs(s))}), with a fertile window in the middle.</span>
        {/if}
      </div>
      <div class="field">
        <strong>{s.fertileHours ? "Chance at the best time" : "Chance on your most fertile day"}</strong>
        <div class="choices three">
          {#each PEAKS as pk}
            <button class="opt" class:on={Math.abs(s.fertilityPeak - pk.v) < 0.01} onclick={() => { s.fertilityPeak = pk.v; commit(); }}>
              <strong>{pk.label}</strong><span>{pk.hint}</span>
            </button>
          {/each}
        </div>
      </div>
      {#if !s.fertileHours}
        <button class="small soft" style="justify-self:start" onclick={newCycle}>Start a new cycle today</button>
      {/if}
      </div>
      <div class="out on">
      <strong class="out-title">⏳ Find out after</strong>
      <div class="field">
        <div class="kinds">
          {#each GRACE as [m, l]}
            <button class:on={(s.graceMinutes ?? null) === m} onclick={() => { s.graceMinutes = m; commit(); }}>{l}</button>
          {/each}
        </div>
        <span class="hint">You'd wait {humanDuration(graceMs(s))} of real time. {s.graceMinutes == null ? `That's 1/20 of the pregnancy length you picked last (${humanDuration(termMs(s))}).` : s.graceMinutes * 60_000 > termMs(s) / 4 ? `Shortened to 1/4 of the pregnancy length you picked last (${humanDuration(termMs(s))}).` : ""} A wait already running switches to this at your next WooHoo, if that ends it sooner.</span>
      </div>
      </div>
    {/if}
  </Section>

  <Section id="babies" title="👶 Babies">
    <div class="field">
      <strong>How many babies</strong>
      <BabyOdds multiples={s.multiples} litter={s.litter ?? null} onchange={(m, l) => { if (m) s.multiples = m; s.litter = l; commit(); }} />
      <span class="hint">Each avatar can have its own (Avatars tab). The number is picked when the pregnancy starts.</span>
    </div>
    <div class="field">
      <strong>Genders</strong>
      <div class="choices two">
        <button class="opt" class:on={s.genderMode === "random"} onclick={() => { s.genderMode = "random"; commit(); }}>
          <strong>Random</strong><span>Each baby is a girl or a boy, revealed at week 20</span>
        </button>
        <button class="opt" class:on={s.genderMode === "off"} onclick={() => { s.genderMode = "off"; commit(); }}>
          <strong>Off</strong><span>No genders shown</span>
        </button>
      </div>
    </div>
  </Section>

  <Section id="belly" title="🫃 Belly">
    <Toggle bind:checked={s.biggerForMultiples} label="Bigger for twins and more" hint="Twins a little bigger, triplets more, quads the most. In a litter, only litters bigger than usual: the more extra babies, the bigger." onchange={() => commit()} />
    <Toggle bind:checked={s.growWhenOverdue} label="Keep growing when overdue" hint="After the due date the belly keeps growing, slowly at first: about a quarter of the way to the biggest size by week 42, all of it by week 46. To make it smaller, turn down Belly_Bigger on your avatar." onchange={() => commit()} />
    <span class="muted small">Both need Bigger Belly from the Pregnancy System SDK (<code>Pregnancy/BellyExtra</code>).</span>
    {#if lacks("bellyExtra")}{@render cantShow("a bigger belly", "Extra size")}{/if}
  </Section>

  <Section id="movement" title="💓 Kicks">
    {#snippet extra()}<span class="pill" class:ok={s.kicks} class:off={!s.kicks}>{s.kicks ? s.kickFrequency : "off"}</span>{/snippet}
    <Toggle bind:checked={s.kicks} label="Kicks" hint="The app sends kicks to your avatar from week 16, even in the tray (not while the belly is hidden)" onchange={() => commit()} />
    {#if canKick(mapInfo?.mapping, worn) === false}{@render cantShow("kicks", "Fetal movement")}{/if}
    {#if s.kicks}
      <div class="field">
        <strong>How often</strong>
        <div class="choices three">
          {#each [["calm", "Calm", "every 8 to 20 min"], ["normal", "Normal", "every 3 to 10 min"], ["active", "Active", "every 1 to 4 min"]] as [k, l, h]}
            <button class="opt" class:on={s.kickFrequency === k} onclick={() => { s.kickFrequency = k as Settings["kickFrequency"]; commit(); }}>
              <strong>{l}</strong><span>{h}</span>
            </button>
          {/each}
        </div>
        <span class="hint">Twins and more kick more often.</span>
      </div>
      <Toggle bind:checked={s.kicksWithPartner} disabled={!s.readLogs} label="More active with the other parent here" hint={s.readLogs ? "Kicks come twice as often (and stronger) while the other parent (the one you're pregnant by) is in the instance" : "Needs log reading (Logs and pictures)"} onchange={() => commit()} />
      <Toggle bind:checked={s.kickMoods} label="Every baby is different" hint="Each pregnancy gets its own personality, from sleepy to bouncy, and busy or quiet spells through the day. Off: every pregnancy kicks the same." onchange={() => commit()} />
      <Toggle bind:checked={s.woohooWakes} label="WooHoos wake the baby up" hint="Giving or receiving while pregnant: a kick comes within seconds and the baby stays busy for 15 minutes. Giving counts even with Use SPS plugs off (then it only wakes the baby)." onchange={() => commit()} />
      <div class="field">
        <strong>Kinds of kicks</strong>
        <Toggle bind:checked={s.allowedKicks.weak} label="Little kicks" hint="From week 16" onchange={() => commit()} />
        <Toggle bind:checked={s.allowedKicks.strong} label="Strong kicks" hint="From week 24" onchange={() => commit()} />
        <Toggle bind:checked={s.allowedKicks.extreme} label="Big kicks" hint="From week 32" onchange={() => commit()} />
      </div>
    {/if}
  </Section>

  <Section id="labor" title="🍼 Labor and birth">
    {#snippet extra()}<span class="pill">{LABOR_STARTS.find((x) => x.k === s.labor.start)?.l}</span>{/snippet}
    <div class="out on">
    <strong class="out-title">🗓️ When it starts</strong>
    <span class="muted small">Labor starts at the first of these that happens. <strong>Labor starts</strong> is the normal way; <strong>Induce at</strong> is a deadline in case it hasn't by then; a <strong>WooHoo</strong> can bring it on sooner.</span>
    <div class="field">
      <strong>Labor starts</strong>
      <div class="choices three">
        {#each LABOR_STARTS as o}
          <button class="opt" class:on={s.labor.start === o.k} onclick={() => { s.labor.start = o.k; commit(); }}>
            <strong>{o.l}</strong><span>{o.h}</span>
          </button>
        {/each}
      </div>
    </div>
    <div class="field">
      <strong>Induce at</strong>
      <div class="segmented">
        {#each [[null, "Off"], [41, "Week 41"], [42, "Week 42"], [43, "Week 43"]] as [w, l]}
          <button class:on={s.labor.induceWeek === w} onclick={() => { s.labor.induceWeek = w as number | null; commit(); }}>{l}</button>
        {/each}
      </div>
      <span class="hint">{s.labor.induceWeek
        ? `A deadline: if labor hasn't started by week ${s.labor.induceWeek} (for "When I say", if you haven't started it), it starts then. It also beats "Resting holds off labor", but still waits for VRChat, the other parent (if that's on) and Safety.`
        : "Off: labor only starts as set above (it could go on overdue). Pick a week as a deadline: labor starts then if it hasn't yet."}</span>
    </div>
    <Toggle bind:checked={s.labor.woohooStarts} label="A WooHoo can start labor" hint="An extra way in, on top of the above: from week 37 each WooHoo has a 25% chance, rising to 75% from week 40" onchange={() => commit()} />
    <Toggle bind:checked={s.labor.waitsForPartner} disabled={!s.readLogs} label="Labor waits for the other parent" hint={s.readLogs ? "Labor doesn't start until the other parent (the one you're pregnant by) is in the instance. Once it starts, it keeps going." : "Needs log reading (Logs and pictures)"} onchange={() => commit()} />
    </div>
    <div class="out on">
    <strong class="out-title">⏱️ How it goes</strong>
    <div class="field">
      <strong>Labor length</strong>
      <div class="segmented">
        {#each [10, 20, 30, 60] as m}
          <button class:on={s.labor.minutes === m} onclick={() => { s.labor.minutes = m; commit(); }}>{m} min</button>
        {/each}
      </div>
      <span class="hint">Real minutes, whatever the pregnancy length. Contractions get closer, the water breaks, then the baby comes.</span>
    </div>
    <div class="field">
      <strong>Contractions start</strong>
      <div class="segmented">
        <button class:on={!s.labor.quietEarly} onclick={() => { s.labor.quietEarly = false; commit(); }}>In early labor</button>
        <button class:on={!!s.labor.quietEarly} onclick={() => { s.labor.quietEarly = true; commit(); }}>After the water breaks</button>
      </div>
      <span class="hint">{s.labor.quietEarly ? "Early labor shows nothing on your avatar (kicks carry on), so the water breaking is the first sign." : "Contractions show from the start of labor, getting closer until the water breaks."}</span>
    </div>
    </div>
    <div class="out" class:on={s.labor.restingHolds}>
    <Toggle bind:checked={s.labor.restingHolds} label="🛋️ Resting holds off labor" hint="Labor only starts, and the water only breaks, while you're standing. Sitting or lying down holds it off (Induce at still starts it)." onchange={() => commit()} />
    {#if s.labor.restingHolds}
      <Toggle checked={s.vrPosture !== false} label="Use SteamVR tracking" hint={status?.postureSource === "steamvr" ? "✓ In use: your headset height, tilt and waist tracker tell if you're up (playspace movers can't fool it)." : "In VR with SteamVR running, your headset height, tilt and waist tracker tell if you're up. Off, or without SteamVR: VRChat's Upright and seats."} onchange={(v) => { s.vrPosture = v; commit(); }} />
      {#if hipWarning(status)}<span class="small cant">⚠️ {hipWarning(status)}</span>{/if}
      {#if s.vrPosture !== false}
        <HeightDoubt />
        <div class="height">
          <span><strong>Your height:</strong> {status?.vrStandingM ? `${status.vrStandingM.toFixed(2)} m` : "not set yet"}</span>
          <div class="row">
            <button class="small soft" onclick={measureHeight} disabled={settingHeight}>📏 Set height now</button>
            {#if status?.vrStandingM}<button class="small soft" onclick={forgetHeight}>Forget</button>{/if}
          </div>
          <span class="hint">With your headset on, stand (or sit up, if that's your normal) and tap. Sitting or lying well below it counts as resting.</span>
        </div>
        <Toggle checked={s.vrHeightAuto !== false} label="Set height automatically" hint="Learns the highest height your headset spends 20 seconds at. Off: only the height you set." onchange={(v) => { s.vrHeightAuto = v; commit(); }} />
      {/if}
    {/if}
    </div>
    <div class="out on">
    <strong class="out-title">🥚 Eggs</strong>
    <div class="field">
      <strong>Eggs hatch after</strong>
      <div class="segmented">
        {#each [[1, "1 hour"], [24, "1 day"], [72, "3 days"], [168, "1 week"]] as [h, label]}
          <button class:on={(s.labor.hatchHours ?? 72) === h} onclick={() => { s.labor.hatchHours = h as number; commit(); }}>{label}</button>
        {/each}
      </div>
      <span class="hint">For avatars with Eggs on (Avatars > edit an avatar). Labor has no water breaking: early labor, then laying. The eggs hatch this long after they're laid (real time, even with the app closed). Home has <strong>Hatch now</strong>.</span>
    </div>
    </div>
    <span class="muted small">Labor only moves while you're in VRChat on an avatar with <code>Pregnancy/Labor</code>. On other avatars, "Welcome your baby" skips straight to the birth. Holding Start in the avatar's menu (from week 37) starts labor too.</span>
    {#if lacks("labor")}{@render cantShow("labor", "Labor")}{/if}
  </Section>

  <Section id="feel" title="📳 Feel it">
    {#snippet extra()}<span class="pill" class:ok={feelOn} class:off={!feelOn}>{feelOn ? "on" : "off"}</span>{/snippet}
    <span class="muted small">Feel kicks and labor on toys, your controllers or a shocker. Turn on what you have. Everything starts off.</span>
    {#if feelOn}
      <div class="field">
        <strong>What you feel</strong>
        <div class="choices three">
          {#each FEEL_WHAT as [k, l, d] (k)}
            <button class="opt" class:on={h[k]} aria-pressed={h[k]} onclick={() => { h[k] = !h[k]; commit(); }}><strong>{l}</strong><span>{d}</span></button>
          {/each}
        </div>
      </div>
    {/if}

    <div class="out" class:on={h.ogb}>
      <Toggle bind:checked={h.ogb} label="🧸 Toys (OGB)" hint="Through OscGoesBrrr. Nothing to add to your avatar." onchange={(on) => toggleOgb(on)} />
      {#if h.ogb}
        <span class="small warn">⚠️ At your own risk. The app isn't a safety device and can fail. <button class="link" onclick={() => confirmAsk({ title: "Toy safety ⚠️", text: OGB_WARNING, ok: "OK", cancel: null })}>Read the warning</button></span>
        <span class="small" class:muted={!!status?.ogbPort}>{status?.ogbPort ? `✅ OGB found (port ${status.ogbPort})` : "⏳ OGB isn't running (or isn't using OSCQuery)"}</span>
        <label class="field">Strength: {Math.round(h.ogbStrength * 100)}%
          <input type="range" min="0.1" max="1" step="0.05" bind:value={h.ogbStrength} oninput={() => commit()} />
        </label>
        <label class="field">Hold longer: {h.ogbHoldMs ? `+${(h.ogbHoldMs / 1000).toFixed(h.ogbHoldMs % 1000 ? 2 : 0)} s` : "off"}
          <input type="range" min="0" max={OGB_HOLD_MAX_MS} step="250" bind:value={h.ogbHoldMs} oninput={() => commit()} />
          <span class="hint">Each buzz lasts this much longer, so short kicks don't feel like a blip.</span>
        </label>
        {#if h.ogbHoldMs > 0}
          <Toggle bind:checked={h.ogbFade} label="Fade out" hint="The extra time eases off instead of stopping at once." onchange={() => commit()} />
        {/if}
        <details class="details">
          <summary>Set up in OGB</summary>
          <span class="hint">In OGB, on a toy, click <strong>Link To...</strong> → <strong>VRC Avatar Parameter</strong> and type one of these:</span>
          <span class="hint"><code>PregnancyOSC/All</code> everything · <code>PregnancyOSC/Kick</code> · <code>PregnancyOSC/Contraction</code> · <code>PregnancyOSC/Moment</code> (water breaking, birth)</span>
          <span class="hint">Works while you're in VRChat (OGB only listens then).</span>
        </details>
        <div class="row"><button class="soft small" disabled={!status?.ogbPort} onclick={() => api.testFeel(true).catch(errorToast)}>Test toys</button></div>
      {/if}
    </div>

    <div class="out" class:on={h.controllers}>
      <Toggle bind:checked={h.controllers} label="🎮 SteamVR controllers" hint="Kicks thump and squirm, contractions squeeze. Trackers can't buzz." onchange={() => commit()} />
      {#if h.controllers}
        <span class="small" class:muted={status?.vrBuzzReady}>{status?.vrBuzzReady ? "✅ Ready" : status?.steamvrRunning ? "⏳ Connecting to SteamVR…" : "⏳ SteamVR isn't running"}</span>
        <span class="small">🔋 Uses more controller battery, mostly in labor (each contraction buzzes for 30 seconds).</span>
        <div class="field">
          <strong>Which hand</strong>
          <div class="choices three">
            {#each [["both", "Both"], ["left", "Left"], ["right", "Right"]] as [k, l]}
              <button class="opt" class:on={h.hand === k} onclick={() => { h.hand = k as HapticSettings["hand"]; commit(); }}><strong>{l}</strong></button>
            {/each}
          </div>
        </div>
        <label class="field">Strength: {Math.round(h.controllerStrength * 100)}%
          <input type="range" min="0.1" max="1" step="0.05" bind:value={h.controllerStrength} oninput={() => commit()} />
        </label>
        <div class="row"><button class="soft small" disabled={!status?.vrBuzzReady} onclick={() => api.testFeel(false).catch(errorToast)}>Test controllers</button></div>
      {/if}
    </div>

    <div class="out" class:on={h.pishock.on}>
      <Toggle bind:checked={h.pishock.on} label="⚡ Shocker (PiShock or OpenShock)" hint="Vibrates for kicks. Shocks only for big moments, and only if you arm them." onchange={(on) => togglePi(on)} />
      {#if h.pishock.on}
        <span class="small warn">⚠️ At your own risk. The app isn't a safety device and can fail. <button class="link" onclick={() => confirmAsk({ title: "Shocker safety ⚠️", text: PI_WARNING, ok: "OK", cancel: null })}>Read the warning</button></span>
        <div class="step">
          <strong>1 · Connection</strong>
          <div class="choices three">
            {#each LINKS as [k, l, d] (k)}
              <button class="opt" class:on={h.pishock.link === k} onclick={() => pickLink(k)}><strong>{l}</strong><span>{d}</span></button>
            {/each}
          </div>
          {#if h.pishock.link === "piShockWeb"}
            <input bind:value={pi.username} placeholder="PiShock username" aria-label="PiShock username" autocomplete="off" />
            <input bind:value={pi.apikey} type="password" placeholder={pi.hasKey ? "API key (saved)" : "API key"} aria-label="PiShock API key" autocomplete="off" />
            <span class="hint">From pishock.com: your API key under Account. Whole seconds only, so kicks are 1-second buzzes. Share-code limits apply on top of the app's.</span>
            <div class="row"><button class="soft small" onclick={saveLogin}>Save</button></div>
          {:else if h.pishock.link === "piShockUsb"}
            <span class="hint">Plug your PiShock hub into this PC by USB (it needs V3 firmware). No internet or account. The hub doesn't say whether a command worked, and share-code limits don't apply here: only the app's.</span>
          {:else}
            <input bind:value={pi.token} type="password" placeholder={pi.hasToken ? "API token (saved)" : "API token"} aria-label="OpenShock API token" autocomplete="off" />
            <span class="hint">From openshock.app: Settings, API tokens.</span>
            <input bind:value={pi.openshockServer} placeholder="Server: https://api.openshock.app" aria-label="OpenShock server" autocomplete="off" />
            <span class="hint">Only if you run your own OpenShock server: its API address. Leave empty for openshock.app.{#if pi.openshockServer.trim().startsWith("http://")} ⚠️ http:// sends your token unencrypted: only use it on your own network.{/if}</span>
            <div class="row"><button class="soft small" onclick={saveLogin}>Save</button></div>
          {/if}
          <span class="hint">Kept on this PC only, encrypted, never in backups.</span>
        </div>
        <div class="step">
          <strong>2 · Your shockers</strong>
        {#each myShockers as x (x.key)}
          <div class="shocker" class:off={!x.role.on}>
            <div class="row">
              <input class="grow" value={x.name} aria-label="Shocker name" onchange={(e) => renameShocker(x, (e.target as HTMLInputElement).value)} />
              <span class="small muted">{x.label}</span>
              <button class="ghost small" onclick={() => removeShocker(x)} aria-label="Remove {x.name}">✕</button>
            </div>
            <Toggle checked={x.role.on} label="On" onchange={(v) => setRole(x, { on: v })} />
            {#if x.role.on}
              <div class="bits">
                {#each ROLE_BITS as [k, l] (k)}
                  <label class="bit"><input type="checkbox" checked={x.role[k]} onchange={(e) => setRole(x, { [k]: (e.target as HTMLInputElement).checked })} />{l}</label>
                {/each}
                <label class="bit shock"><input type="checkbox" checked={x.role.shocks} onchange={(e) => { const el = e.target as HTMLInputElement; const v = el.checked; el.checked = x.role.shocks; setRole(x, { shocks: v }); }} />⚡ May shock</label>
              </div>
              <div class="row">
                <button class="soft small" disabled={piBusy || !status?.pishockReady} onclick={() => testPi(x, "vibrate")}>Test vibrate</button>
                <button class="soft small" disabled={piBusy || !status?.pishockReady} onclick={() => testPi(x, "beep")}>Test beep</button>
                {#if x.role.shocks}
                  <button class="soft small danger" disabled={piBusy || !status?.pishockReady || !status?.pishockArmed} title={status?.pishockArmed ? "" : "Arm shocks first"} onclick={() => testPi(x, "shock")}>Test shock ⚡</button>
                {/if}
              </div>
              {#if x.role.shocks && !status?.pishockArmed}<span class="hint">Test shock works once shocks are armed (below).</span>{/if}
            {/if}
          </div>
        {:else}
          <span class="hint">None yet. Add one below.</span>
        {/each}
        {#if h.pishock.link === "piShockWeb"}
          <div class="row">
            <input class="grow" bind:value={newCode} placeholder="Share code" aria-label="PiShock share code" autocomplete="off" />
            <input class="grow" bind:value={newName} placeholder="Name (e.g. Left)" aria-label="Shocker name" autocomplete="off" />
            <button class="soft small" disabled={!newCode.trim()} onclick={() => addShocker(newCode, newName)}>Add</button>
          </div>
          <span class="hint">One share code per shocker, from its Share button on pishock.com.</span>
        {:else}
          <div class="row"><button class="soft small" disabled={piBusy || (h.pishock.link === "openShock" && !pi.token.trim() && !pi.hasToken)} onclick={findShockers}>{h.pishock.link === "piShockUsb" ? "Find shockers on the hub" : "Find my shockers"}</button></div>
          {#if found?.length}
            {#each found as f (f.id)}
              {@const added = pi.shockers.some((x) => x.link === h.pishock.link && x.id === f.id)}
              <div class="row">
                <span class="grow small">{f.name}{#if f.paused} <span class="muted">(paused)</span>{/if}</span>
                <button class="soft small" disabled={added} onclick={() => addShocker(f.id, f.name)}>{added ? "Added" : "Add"}</button>
              </div>
            {/each}
          {/if}
        {/if}
          <span class="hint">Each shocker feels what's ticked. The limits are shared by all of them.</span>
          {#if piMsg}<span class="small muted">{piMsg}</span>{:else if status?.pishockLast}<span class="small muted">Last: {status.pishockLast}</span>{/if}
        </div>
        <label class="step">
          <strong>3 · Vibration: {h.pishock.vibrate}</strong>
          <input type="range" min="1" max="100" step="1" bind:value={h.pishock.vibrate} oninput={() => commit()} />
          <span class="hint">A big kick. Smaller kicks are softer and shorter. At most one command every 3 seconds.</span>
        </label>
        <div class="step">
          <strong>4 · ⚡ Shocks (big moments only)</strong>
        <Toggle bind:checked={h.pishock.shockContractions} label="Contractions" onchange={() => commit()} />
        <Toggle bind:checked={h.pishock.shockMoments} label="Water breaking and birth" onchange={() => commit()} />
        <label class="field">Shock strength: {h.pishock.shockMax}
          <input type="range" min="1" max={SHOCK_HARD_MAX} step="1" bind:value={h.pishock.shockMax} oninput={() => commit()} />
          <span class="hint">Never over {SHOCK_HARD_MAX}. Always 1 second, at most one a minute and 10 an hour (then it vibrates instead). Kicks never shock.</span>
        </label>
        {#if status?.pishockArmed}
          <span class="small warn">⚡ Shocks are armed until the app closes.</span>
          <div class="row"><button class="small" onclick={() => armShocks(false)}>Disarm shocks</button></div>
        {:else}
          <span class="hint">Off until you arm them, every time the app starts, and only on shockers set to ⚡ May shock. Until then big moments vibrate.</span>
          <div class="row"><button class="soft small danger" disabled={!status?.pishockReady || (!h.pishock.shockContractions && !h.pishock.shockMoments) || !myShockers.some((x) => x.role.on && x.role.shocks)} onclick={() => armShocks(true)}>Arm shocks</button></div>
        {/if}
        </div>
        <span class="small muted">VRChat's Safe Mode (the panic button) stops everything here and disarms shocks. Disarming stops anything running too (USB and OpenShock).</span>
      {/if}
    </div>
  </Section>

  <h3 class="cat" hidden={searching}>App</h3>
  <Section id="notifications" title="🔔 Notifications">
    {#snippet extra()}<span class="pill" class:ok={vrTargets.length > 0} class:off={vrTargets.length === 0}>VR: {vrTargets.length ? vrTargets.map((t) => VR_APP_NAMES[t]).join(" + ") : "nowhere now"}</span>{/snippet}
    <span class="hint">Labor, births, achievements and more.</span>
    <strong class="sub">🖥️ Desktop</strong>
    <Toggle bind:checked={s.notifications} label="Desktop notifications" hint="Your computer's own pop-ups (Windows, Linux, macOS). Skipped when they show in your headset instead." onchange={() => commit()} />
    <strong class="sub">🥽 In VR</strong>
    <span class="hint">In your headset, in whichever of these is on and running.</span>
    <Toggle checked={vn.xsoverlay} label="XSOverlay" hint={status?.xsoverlayRunning ? "✓ Running" : "Not running"} onchange={(v) => setNotices("xsoverlay", v)} />
    <Toggle checked={vn.ovrToolkit} label="OVR Toolkit" hint={status?.ovrToolkitRunning ? "✓ Running" : "Not running"} onchange={(v) => setNotices("ovrToolkit", v)} />
    <Toggle checked={vn.steamvr} label="SteamVR (fallback)" hint={`Only when XSOverlay and OVR Toolkit aren't showing them. ${status?.steamvrRunning ? "✓ Running" : "Not running"}`} onchange={(v) => setNotices("steamvr", v)} />
    <div class="row">
      <button class="small soft" onclick={testNotice} disabled={testingNotice}>🔔 Send a test</button>
      <span class="hint">Goes where a real one would: your headset, else the desktop.</span>
    </div>
  </Section>

  <Section id="startup" title="🚀 Starting and closing">
    <Toggle bind:checked={s.startWithOs} label="Start when I log in" onchange={() => commit(true)} />
    <Toggle bind:checked={s.startWithSteamvr} label="Start with SteamVR" hint={status?.steamvrRunning ? "✓ SteamVR is running" : "SteamVR isn't running"} onchange={() => commit(true)} />
    <div class="field">
      <strong>When it starts by itself</strong>
      <div class="segmented">
        <button class:on={!s.startInTray} onclick={() => { s.startInTray = false; commit(); }}>Open the window</button>
        <button class:on={s.startInTray} disabled={!trayOk} onclick={() => { s.startInTray = true; commit(); }}>Stay in the tray</button>
      </div>
      <span class="hint">At log-in or with SteamVR. Opening it yourself always shows the window.</span>
    </div>
    <div class="field">
      <strong>Closing the window</strong>
      <div class="segmented">
        <button class:on={s.closeToTray} disabled={!trayOk} onclick={() => { s.closeToTray = true; commit(); }}>Keep running in the tray</button>
        <button class:on={!s.closeToTray} onclick={() => { s.closeToTray = false; commit(); }}>Quit the app</button>
      </div>
      {#if !trayOk}<span class="hint">There's no tray on this desktop, so closing quits.</span>{/if}
    </div>
    <div class="field">
      <strong>When SteamVR closes</strong>
      <div class="segmented">
        <button class:on={!s.exitWithSteamvr} onclick={() => { s.exitWithSteamvr = false; commit(); }}>Keep running</button>
        <button class:on={s.exitWithSteamvr} onclick={() => { s.exitWithSteamvr = true; commit(); }}>Quit the app</button>
      </div>
    </div>
  </Section>

  <Section id="look" title="🎨 Look">
    <div class="out on">
    <strong class="out-title">🎨 Colors</strong>
    <div class="field">
      <strong>Theme</strong>
      <div class="segmented">
        {#each [["system", "Follow system"], ["light", "Light"], ["dark", "Dark"], ["black", "Black"]] as [m, l]}
          <button class:on={s.theme.mode === m && !ownBackgroundOn} onclick={() => setThemeMode(m as Settings["theme"]["mode"])}>{l}</button>
        {/each}
      </div>
      {#if s.theme.mode === "black"}<span class="hint">True black, for OLED screens.</span>{/if}
    </div>
    <div class="field">
      <strong>Color</strong>
      <div class="swatches">
        {#each PALETTES as pl}
          {@const on = !s.theme.customAccent && s.theme.palette === pl.id}
          <button class="swatch" class:on style="--sw:{pl.color}" aria-pressed={on} onclick={() => { s.theme.palette = pl.id; s.theme.customAccent = false; commit(); }}>
            <span class="dot">{#if on}✓{/if}</span>{pl.label}
          </button>
        {/each}
        <button class="swatch custom" class:on={s.theme.customAccent} style="--sw:{s.theme.customAccent ? s.theme.accent : 'transparent'}" aria-expanded={pickingColor} onclick={openCustom}>
          <span class="dot">{#if s.theme.customAccent}✓{/if}</span>Custom
        </button>
      </div>
      {#if pickingColor && s.theme.customAccent}
        <strong class="small">Accent</strong>
        <span class="hint">Buttons, toggles and the progress ring.</span>
        <AccentPicker value={s.theme.accent} onchange={(c) => { s.theme.accent = c; commit(); }} />
        <strong class="small">Background</strong>
        {#if s.theme.mode === "black"}
          <span class="hint">Black keeps its true black backgrounds. Pick another theme above to change them.</span>
        {:else}
          <div class="segmented">
            <button class:on={!s.theme.background} onclick={() => { s.theme.background = null; commit(); }}>Follow accent</button>
            <button class:on={!!s.theme.background} onclick={ownBackground}>My own</button>
          </div>
          {#if s.theme.background}
            <span class="hint">The page and cards use exactly this color. A dark one gives the dark look and a light one the light look; picking a theme above goes back to Follow accent.</span>
            <AccentPicker value={s.theme.background} onchange={(c) => { s.theme.background = c; commit(); }} />
          {/if}
        {/if}
        <span class="hint">Text and borders follow by themselves, so they stay readable.</span>
      {:else if s.theme.customAccent}
        <span class="hint">Your own colors. Tap Custom to change them.</span>
      {:else}
        <span class="hint">A full set of matching colors, or Custom to pick your own.</span>
      {/if}
    </div>
    </div>
    <div class="out" class:on={s.privacyMode || !!autoNow}>
    <Toggle bind:checked={s.privacyMode} label="🙈 Privacy mode" hint="For streaming and screenshots: everyone gets a made-up name (like “Sleepy Otter”, always the same for the same person) and their pictures are blurred. Nothing changes in VRChat. While it's on, a 🙈 Private pill at the top turns it off." onchange={() => commit(true)} />
    <Toggle bind:checked={s.privacyWhenRecording} label="Turn on while streaming or recording" hint={autoNow ? `On right now: ${autoNow} is running. It turns off again when it closes.` : "While OBS, Streamlabs, XSplit, Twitch Studio, Bandicam, PRISM, Meld or LIV runs, privacy mode turns on by itself. Hover the 🙈 pill to see why."} onchange={() => { commit(true); syncAutoPrivacy(app.status?.recordingApp, s.privacyWhenRecording); }} />
    {#if s.privacyMode || autoNow}
      <Toggle bind:checked={s.privacyShowMe} label="Still show me" hint={s.privacyShowMe ? "Your own name and picture stay; only other people are hidden" : "You show as “You”, with your picture blurred too"} onchange={() => commit(true)} />
    {/if}
    </div>
  </Section>

  <TroubleshootCard />

  <Section id="updates" title="✨ Updates">
    {#snippet extra()}{#if app.update}<span class="pill">New!</span>{/if}{/snippet}
    <span class="muted small">You have version {app.version || "?"}.</span>
    {#if app.update}
      <strong class="small">{app.update.beta ? "Beta" : "Version"} {app.update.version} is ready!</strong>
      {#if app.update.notes}<p class="muted small notes">{app.update.notes}</p>{/if}
      <div class="row">
        <button class="small" disabled={!!updating} onclick={installNow}>{updating === "installing" ? "Updating…" : "Update now"}</button>
      </div>
    {:else}
      <div class="row">
        <button class="soft small" disabled={!!updating} onclick={checkNow}>{updating === "checking" ? "Checking…" : "Check for updates"}</button>
      </div>
    {/if}
    <Toggle bind:checked={s.betaUpdates} disabled={!!updating} label="Try the next beta 🧪" hint="Get the next update early, while it's still being tested. Only for that one beta: once it comes out as a normal update (or if there's no beta right now), this turns off again." onchange={betasChanged} />
    {#if app.version}
      <div class="row">
        <button class="soft small" onclick={() => showWhatsNew(app.version)}>What's new in {app.version}</button>
        <button class="soft small" onclick={() => api.openReleasePage(null).catch(errorToast)}>All updates</button>
      </div>
    {/if}
  </Section>

  <Section id="help-app" title="💕 Help the app">
    <span class="muted small">Enjoying it? A star lets me know, and it helps others find the app.</span>
    <div class="row">
      <button class="soft small" onclick={() => api.openRepoPage().catch(errorToast)}>⭐ Star it on GitHub</button>
      <button class="soft small" onclick={() => api.openFeedbackPage().catch(errorToast)}>💡 Make a suggestion</button>
    </div>
    <span class="muted small">These VRChat requests would make the app better. Vote, and add a comment saying why you'd like it (comments count more than votes).</span>
    {#each VOTES as v (v.id)}
      <div class="vote">
        <div><strong class="small">{v.title}</strong><br /><span class="muted small">{v.why}</span></div>
        <button class="soft small" onclick={() => api.openVotePage(v.id).catch(errorToast)}>Vote</button>
      </div>
    {/each}
  </Section>

  <Section id="backup" title="🗂 Backup and reset">
    <strong class="small">Backup</strong>
    <div class="row">
      <button class="soft small" onclick={exportBackup}>Export</button>
      <button class="soft small" onclick={importBackup}>Import</button>
    </div>
    <strong class="small">Reset</strong>
    <span class="hint">A copy of your data is saved first, just in case.</span>
    <div class="resets">
      {#each RESETS as r}
        <button class="soft small" class:danger={r.kind === "everything"} onclick={() => reset(r)}>{r.emoji} {r.label}</button>
      {/each}
    </div>
  </Section>

  <Section id="advanced" title="🛠 Advanced">
    {#snippet extra()}{#if mapInfo}<span class="pill">{mapInfo.syncedBitsAll} synced bits</span>{/if}{/snippet}
    <p class="muted small">Only needed if your avatar uses its own parameter names, or you want other parameters to follow you between avatars.</p>


    <div class="out on">
    <strong class="out-title">📋 Parameter names</strong>
    <p class="muted small">What the app drives or reads on your avatar. Leave a name empty to turn one off. If one avatar uses different names, set them on its page under Avatars.</p>
    {#if mapInfo}
      <strong>✅ Required</strong>
      <p class="muted small">The app can't work on an avatar without these.</p>
      <div class="params">
        {#each REQUIRED.filter((k) => mapInfo!.mapping.parameters[k]) as k}{@render param(k, null)}{/each}
      </div>
      <details class="details">
      <summary>✨ Features (optional)</summary>
      <p class="muted small">Optional. Each one turns something on; without it, that feature just doesn't show. The menu buttons are made for this app, so their names are fixed.</p>
      <div class="params">
        {#each FEATURES as f}
          {#each f.keys.filter((k) => mapInfo!.mapping.parameters[k]) as k}{@render param(k, PARAM_INFO[k]?.label === f.label ? null : f.label)}{/each}
        {/each}
      </div>
      </details>
    {/if}
    </div>

    <div class="out on">
    <strong class="out-title">🔁 Follow you (Sync)</strong>
    <p class="muted small">Your own avatar's parameters that follow you onto every avatar. The app remembers the last value it sees in-game (or that you set in Settings > Follow you) and sends it again whenever you switch avatars. Hide belly, Fetal sounds and Who sees it are built in: rename them if your avatar uses other names, but they can't be removed. Add anything else you like.</p>
    <div class="params">
      {#each syncList as row, i}
        {@const why = clash(row)}
        <div class="syncrow" class:bad={!!why}>
          {#if row.role}
            <span class="builtin"><strong>{SYNC_ROLES[row.role]}</strong> <span class="pill">built-in · {SYNC_ROLE_TYPES[row.role]}</span></span>
            <input class="grow" bind:value={row.name} placeholder={SYNC_ROLE_NAMES[row.role]} aria-label="{SYNC_ROLES[row.role]} parameter name" />
          {:else}
            <input class="grow" bind:value={row.name} placeholder="Pregnancy/Something" aria-label="Parameter name" />
            <select bind:value={row.type} aria-label="Type">
              <option value="bool">bool</option>
              <option value="int">int</option>
              <option value="float">float</option>
            </select>
            <button class="icon soft" onclick={() => removeSync(i)} aria-label="Remove {row.name}">✕</button>
          {/if}
          {#if why}
            <span class="small remembered warn-text">⛔ {why}</span>
          {:else}
            <span class="muted small remembered">Remembered: {remembered(row)}</span>
          {/if}
        </div>
      {:else}
        <p class="muted small">Nothing synced yet.</p>
      {/each}
    </div>
    <button class="small soft" style="justify-self:start" onclick={addSync}>+ Add a parameter</button>
    <div class="field">
      <strong>Wait before remembering a change</strong>
      <span class="hint">Switching avatars in this time drops the change (it's the new avatar's own value). With VRChat log reading on, switches are also caught from the log.</span>
      <div class="segmented">
        {#each [[1000, "1 s"], [2000, "2 s"], [3000, "3 s"], [5000, "5 s"]] as [ms, l]}
          <button class:on={s.syncWaitMs === ms} onclick={() => { s.syncWaitMs = ms as number; commit(); }}>{l}</button>
        {/each}
      </div>
    </div>
    </div>

    {#if mapInfo}
      <details class="out details">
      <summary class="out-title">💓 Kick values</summary>
      <p class="muted small">Sent to Fetal movement. The SDK plays a different kick for 1, 2 and 3, and goes back to 0 after the hold time. During labor, the contraction value is held for 30 s instead. If your avatar also makes its own random kicks, have its kick layer pause while <code>Pregnancy/AppActive</code> is on. Avatars with Kick request (newer SDKs) get 1 to 4 there instead and pick the kick themselves, so these don't apply.</p>
      <div class="kickvals">
        <label class="field">Little<input type="number" bind:value={mapInfo.mapping.kicks.weak} /></label>
        <label class="field">Strong<input type="number" bind:value={mapInfo.mapping.kicks.strong} /></label>
        <label class="field">Big<input type="number" bind:value={mapInfo.mapping.kicks.extreme} /></label>
        <label class="field">Hold (ms)<input type="number" min="100" step="100" bind:value={mapInfo.mapping.kicks.holdMs} /></label>
        <label class="field">Contraction<input type="number" bind:value={mapInfo.mapping.kicks.contraction} /></label>
      </div>
      </details>

      <div class="row">
        {#if namesChanged}<button onclick={saveNames} disabled={anyClash}>Save changes</button>{/if}
        <span class="grow"></span>
        <button class="soft small" onclick={resetNames}>Reset to defaults</button>
        {#if inTauri}<button class="ghost small" onclick={() => api.openPath(mapInfo!.path)}>Open the file</button>{/if}
      </div>
    {/if}
  </Section>

  {#if searching}
    <!-- Only the matching cards while searching. -->
  {:else if inTauri}
    <div class="row quit">
      <button class="danger small" onclick={quit}>Quit app</button>
    </div>
  {:else if !s.debug}
    <p class="muted small center">Preview tip: tap the title 5 times for the debug tools.</p>
  {/if}

  {#if app.data?.settings.debug}
    <DebugPanel />
  {/if}
</div>

<style>
  /* A small heading for a group inside a card. */
  .sub {
    margin-top: 6px;
    font-size: 0.9rem;
  }
  /* SteamVR: your height, for "Resting holds off labor". */
  .height {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .chat-preview {
    padding: 8px 12px;
    border-radius: 12px;
    background: var(--bg-3);
    font-weight: 600;
    font-size: 0.9rem;
    align-self: flex-start;
    max-width: 100%;
    overflow-wrap: anywhere;
  }
  .chat-events {
    display: grid;
    grid-template-columns: minmax(130px, auto) 1fr;
    gap: 6px 10px;
    align-items: center;
  }
  .chat-ev {
    display: flex;
    align-items: center;
    gap: 8px;
    font-weight: 700;
    font-size: 0.9rem;
    cursor: pointer;
  }
  .chat-ev input {
    accent-color: var(--accent);
    width: 16px;
    height: 16px;
    margin: 0;
  }
  .chat-ev.off {
    color: var(--muted);
  }
  .chat-text:disabled {
    opacity: 0.45;
  }
  @media (max-width: 420px) {
    .chat-events {
      grid-template-columns: 1fr;
    }
  }
  .err {
    color: var(--danger);
    font-weight: 700;
  }
  .page {
    max-width: 560px;
    margin: 0 auto;
    padding: 6px 16px 40px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .socket {
    display: grid;
    grid-template-columns: 1fr 1.4fr;
    gap: 10px;
    align-items: center;
    padding: 4px 0;
  }
  .meter {
    position: relative;
    height: 10px;
    background: var(--bg-2);
    border-radius: 99px;
    overflow: hidden;
  }
  .meter div {
    height: 100%;
    background: var(--muted);
    transition: width 0.2s;
  }
  .meter div.over {
    background: var(--accent);
  }
  .meter .line {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 2px;
    background: var(--text);
    opacity: 0.6;
  }
  .kinds {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .kinds button {
    padding: 5px 12px;
    font-size: 0.85rem;
    background: var(--bg-3);
    color: var(--text);
  }
  .kinds button.on {
    background: var(--accent);
    color: var(--accent-text, #fff);
  }
  .choices {
    display: grid;
    gap: 8px;
  }
  .choices.three {
    grid-template-columns: repeat(3, 1fr);
  }
  .choices.two {
    grid-template-columns: repeat(2, 1fr);
  }
  .opt {
    flex-direction: column;
    align-items: flex-start;
    text-align: left;
    white-space: normal;
    gap: 1px;
    background: var(--bg);
    color: var(--text);
    border: 2px solid var(--line);
    border-radius: 14px;
    padding: 9px 10px;
  }
  .opt span {
    font-weight: 600;
    font-size: 0.75rem;
    color: var(--muted);
  }
  .opt.on {
    border-color: var(--accent);
    background: var(--bg-3);
  }
  .params {
    display: flex;
    flex-direction: column;
    gap: 10px;
    margin: 4px 0 8px;
  }
  .param {
    display: flex;
    flex-direction: column;
    gap: 3px;
    background: var(--bg);
    border-radius: 14px;
    padding: 10px 12px;
  }
  .ptop {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
  }
  .swatches {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .swatch {
    position: relative;
    display: inline-flex;
    align-items: center;
    gap: 7px;
    padding: 5px 12px 5px 5px;
    border-radius: 999px;
    border: 1.5px solid transparent;
    background: var(--bg-3);
    color: var(--text);
    font: inherit;
    font-weight: 700;
    font-size: 0.9rem;
    box-shadow: none;
    cursor: pointer;
  }
  .swatch.on {
    border-color: var(--sw);
    background: color-mix(in srgb, var(--sw) 16%, var(--bg-3));
  }
  .dot {
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 50%;
    background: var(--sw);
    color: #fff;
    font-size: 0.75rem;
    text-shadow: 0 1px 2px rgba(0, 0, 0, 0.35);
  }
  /* Custom before one is picked: a little rainbow. */
  .custom:not(.on) .dot {
    background: conic-gradient(#f59ac0, #ffad7a, #f7d774, #6fcfac, #7fb8f5, #b39bff, #f59ac0);
  }
  .custom.on {
    border-color: var(--accent);
  }
  .kickvals {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(96px, 1fr));
    gap: 8px;
    margin-bottom: 8px;
  }
  .kickvals input {
    width: 100%;
  }
  code {
    background: var(--bg-3);
    padding: 1px 6px;
    border-radius: 6px;
  }
  .syncrow {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
    background: var(--bg);
    border-radius: 14px;
    padding: 8px 10px;
  }
  .syncrow select {
    width: 80px;
  }
  .fixed {
    padding: 8px 10px;
    border-radius: var(--radius);
    background: var(--bg-3);
    font-size: 0.85rem;
  }
  .remembered,
  .builtin {
    flex-basis: 100%;
  }
  .syncrow.bad {
    box-shadow: inset 0 0 0 2px var(--danger);
  }
  .cant {
    padding: 6px 10px;
    border-radius: var(--radius);
    background: color-mix(in srgb, var(--warn) 18%, transparent);
  }
  .link-inline {
    background: none;
    padding: 0;
    color: var(--accent);
    font-size: inherit;
    text-decoration: underline;
  }
  .warn-text {
    color: var(--danger);
    font-weight: 700;
  }
  .resets {
    display: grid;
    grid-template-columns: repeat(2, 1fr);
    gap: 6px;
  }
  .cat {
    margin: 8px 4px -6px;
    font-size: 0.78rem;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--muted);
  }
  .cat[hidden] {
    display: none;
  }
  .warn { color: var(--danger, #e0605c); }
  .link { background: none; border: none; padding: 0; color: var(--accent); font: inherit; font-weight: 600; cursor: pointer; }
  /* Feel it: one card per output, the shocker's setup in numbered steps. */
  .out { display: grid; gap: 8px; padding: 4px 12px 10px; border: 1px solid var(--line); border-radius: 14px; }
  .out.on { border-color: color-mix(in srgb, var(--accent) 45%, var(--line)); background: color-mix(in srgb, var(--accent) 4%, transparent); }
  .out:not(.on) { padding-bottom: 4px; }
  .step { display: grid; gap: 6px; padding-top: 8px; border-top: 1px dashed var(--line); }
  .out-title { padding-top: 8px; }
  .out > summary.out-title { color: var(--text); font-size: 1rem; padding-bottom: 4px; }
  .out span.hint { font-weight: 400; color: var(--muted); font-size: 0.8rem; }
  .out details { display: grid; gap: 4px; }
  .shocker { display: grid; gap: 4px; padding: 8px 10px; border: 1px solid var(--line); border-radius: 12px; }
  .shocker.off { opacity: 0.7; }
  .bits { display: flex; flex-wrap: wrap; gap: 6px 14px; }
  .bit { display: flex; align-items: center; gap: 5px; font-size: 0.85rem; cursor: pointer; }
  .bit.shock { color: var(--danger); font-weight: 600; }
  .vote { display: flex; align-items: center; justify-content: space-between; gap: 10px; }
  .search {
    width: 100%;
  }
  /* The VRChat card's ports and addresses, folded away. */
  .details summary {
    cursor: pointer;
    font-size: 0.82rem;
    font-weight: 700;
    color: var(--muted);
  }
  .details[open] summary {
    margin-bottom: 6px;
  }
  .sub {
    margin: 10px 0 0;
    font-size: 1rem;
  }
  .quit {
    justify-content: center;
  }
  .center {
    text-align: center;
  }
  @media (max-width: 440px) {
    .choices.three,
    .choices.two {
      grid-template-columns: 1fr;
    }
  }
  .notes {
    margin: 0;
    white-space: pre-wrap;
  }
  .path {
    word-break: break-all;
  }
</style>
