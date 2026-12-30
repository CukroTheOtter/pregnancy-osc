<script lang="ts">
  import { CUSTOM_VARS, HEX, customColors, ownIsDark } from "./lib/theme";
  import { onMount } from "svelte";
  import { app, init, toast, type View } from "./lib/app.svelte";
  import { api, inTauri } from "./lib/api";
  import type { Settings as SettingsData } from "./lib/types";
  import { avatarName } from "./lib/scope";
  import { isPrivate } from "./lib/privacy";
  import { autoPrivacy, autoPrivacyReason } from "./lib/autoPrivacy.svelte";
  import Toasts from "./components/Toasts.svelte";
  import ConfirmDialog from "./components/ConfirmDialog.svelte";
  import WhatsNew from "./components/WhatsNew.svelte";
  import AvatarPic from "./components/AvatarPic.svelte";
  import LinkInfo from "./components/LinkInfo.svelte";
  import Home from "./views/Home.svelte";
  import Partners from "./views/Partners.svelte";
  import Avatars from "./views/Avatars.svelte";
  import Settings from "./views/Settings.svelte";
  import Me from "./views/Me.svelte";

  onMount(() => {
    init();
  });

  // Light/dark, following the system unless chosen.
  let systemDark = $state(typeof matchMedia !== "undefined" && matchMedia("(prefers-color-scheme: dark)").matches);
  onMount(() => {
    const mq = matchMedia("(prefers-color-scheme: dark)");
    const on = (e: MediaQueryListEvent) => (systemDark = e.matches);
    mq.addEventListener("change", on);
    return () => mq.removeEventListener("change", on);
  });
  $effect(() => {
    const theme = app.data?.settings.theme;
    const mode = theme?.mode ?? "system";
    const root = document.documentElement;
    // A background of your own decides light or dark by itself.
    const own = theme?.customAccent && mode !== "black" ? ownIsDark(theme.background) : null;
    const dark = own ?? (mode === "dark" || mode === "black" || (mode === "system" && systemDark));
    root.dataset.palette = theme?.palette || "strawberry";
    root.dataset.theme = dark ? "dark" : "light";
    // Black: dark with true black backgrounds, for OLED screens.
    if (mode === "black") root.dataset.black = "";
    else delete root.dataset.black;
    // Your own colors: a whole theme in place of the palette.
    CUSTOM_VARS.forEach((v) => root.style.removeProperty(v));
    if (theme?.customAccent && HEX.test(theme.accent)) {
      const colors = customColors(theme.accent, theme.background, mode === "black" ? "black" : dark ? "dark" : "light");
      Object.entries(colors).forEach(([v, c]) => root.style.setProperty(v, c));
    }
  });

  const TABS: { id: View; label: string; icon: string }[] = [
    { id: "home", label: "Home", icon: "🏡" },
    { id: "me", label: "Me", icon: "🏆" },
    { id: "partners", label: "Partners", icon: "💞" },
    { id: "avatars", label: "Avatars", icon: "🎭" },
    { id: "settings", label: "Settings", icon: "⚙️" },
  ];

  // Hidden debug mode: tap the title 5 times within 3 seconds.
  let taps: number[] = [];
  async function tapTitle() {
    const now = Date.now();
    taps = [...taps.filter((t) => now - t < 3000), now];
    if (taps.length < 5 || !app.data) return;
    taps = [];
    const on = !app.data.settings.debug;
    const s = { ...($state.snapshot(app.data.settings) as SettingsData), debug: on };
    await api.saveSettings(s);
    app.data.settings.debug = on;
    toast(on ? "🛠 Debug mode on" : "Debug mode off", on ? "Find it at the bottom of Settings." : undefined, "info", 4000);
    if (on) app.view = "settings";
  }

  // Privacy mode: hides names and blurs pictures (streaming, screenshots).
  const privacy = $derived(isPrivate(app.data));
  const autoReason = $derived(autoPrivacyReason());
  const privacyTitle = $derived(
    app.data?.settings.privacyMode
      ? "Privacy mode is on: made-up names, blurred pictures. Click to turn it off."
      : `Privacy mode turned on by itself because ${autoReason} is running: made-up names, blurred pictures. Click to turn it off until ${autoReason} closes.`,
  );
  async function togglePrivacy() {
    if (!app.data) return;
    // On by itself: off until that app closes (the setting isn't touched).
    if (!app.data.settings.privacyMode) {
      autoPrivacy.off = true;
      toast("Privacy mode off", `It comes back the next time a recording app starts. Change this in Settings → Look.`, "info", 4000);
      return;
    }
    autoPrivacy.off = true;
    const on = !app.data.settings.privacyMode;
    const s = { ...($state.snapshot(app.data.settings) as SettingsData), privacyMode: on };
    try {
      await api.saveSettings(s);
      app.data.settings.privacyMode = on;
      toast(on ? "🙈 Privacy mode on" : "Privacy mode off", on ? "People get made-up names and blurred pictures." : undefined, "info", 3000);
    } catch {
      toast("Couldn't change privacy mode", undefined, "error");
    }
  }

  const status = $derived(app.status);
  const wearing = $derived(app.data?.currentAvatarId ? avatarName(app.data, app.data.currentAvatarId) : null);
  // Switching avatars: the app is waiting for the new one (and keeps a hidden belly hidden).
  const hidden = $derived(!!status?.hideBelly && (app.data?.syncValues?.[status.hideBelly] ?? 0) > 0.5);

  /** A tab: tapping Settings again while there's something to fix goes to Troubleshooting. */
  // Looking at Home clears its outline.
  $effect(() => {
    if (app.view === "home") app.homeNews = false;
  });

  function tabClick(id: View) {
    if (id === "settings" && app.view === "settings" && app.problems.length) app.openSection = { id: "troubleshooting", n: Date.now() };
    app.view = id;
  }
</script>

<div class="shell">
  <header class="top">
    <img src="/icon.svg" alt="" width="30" height="30" />
    <div class="titles">
      <span class="title-row">
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
        <strong class="title" onclick={tapTitle}>Pregnancy OSC</strong>
        <!-- A beta build (version like 0.20.0-beta.1): click for Settings. -->
        {#if app.version.includes("-beta")}
          <button class="beta-btn" onclick={() => (app.view = "settings")} title="You're on beta {app.version}. Thanks for testing! Problems or ideas: Settings > Help the app.">
            <span class="pill beta">🧪 Beta</span>
          </button>
        {/if}
      </span>
      {#if wearing}
        <button class="wearing" onclick={() => (app.view = "avatars")} title="Your avatars">
          {#if app.data?.settings.showPictures && app.data.currentAvatarId}<AvatarPic id={app.data.currentAvatarId} size={16} />{:else}👗{/if}
          {wearing}
        </button>
      {/if}
      {#if status?.avatarLoading}
        <span class="switching">⏳ {hidden ? "Loading avatar · keeping your belly hidden 🙈" : "Loading avatar…"}</span>
      {/if}
    </div>
    <span class="grow"></span>
    <!-- Only while privacy mode is on (turned on in Settings > Look): a reminder, click to turn it off. -->
    {#if privacy}
      <button class="privacy" onclick={togglePrivacy} title={privacyTitle}>
        <span class="pill">🙈 Private</span>
      </button>
    {/if}
    <!-- Hover (or focus) shows how it's linked; click opens Settings. -->
    <div class="link">
      <button class="link-btn" onclick={() => (app.view = "settings")} aria-label="Link details (opens Settings)">
        {#if !inTauri}
          <span class="pill warn">Preview</span>
        {:else if status?.unity}
          <span class="pill warn">🎮 Unity test</span>
        {:else if status?.oscActive && status.vrchatRunning}
          <span class="pill ok"><span class="dot"></span>Linked</span>
        {:else}
          <span class="pill off"><span class="dot"></span>{status?.vrchatRunning ? "No OSC" : "Waiting for VRChat"}</span>
        {/if}
      </button>
      {#if status}
        <div class="link-pop" role="tooltip"><LinkInfo {status} /></div>
      {/if}
    </div>
  </header>

  <nav class="tabs" aria-label="Main" style="--i:{Math.max(0, TABS.findIndex((t) => t.id === app.view))}">
    <span class="glide" aria-hidden="true"></span>
    {#each TABS as t}
      <button
        class="tab"
        class:on={app.view === t.id}
        class:warn={t.id === "settings" && app.problems.length > 0}
        class:news={t.id === "home" && app.homeNews && app.view !== "home"}
        aria-current={app.view === t.id ? "page" : undefined}
        title={t.id === "settings" && app.problems.length ? `${app.problems.length} thing${app.problems.length > 1 ? "s" : ""} to fix${app.view === "settings" ? ": tap to see" : ": tap twice to see"}` : undefined}
        onclick={() => tabClick(t.id)}
      >
        <span aria-hidden="true">{t.icon}</span>
        {t.label}
      </button>
    {/each}
  </nav>

  <main>
    {#if !app.ready || !app.data}
      <div class="loading">Warming up…</div>
    {:else if app.view === "me"}
      <Me />
    {:else if app.view === "partners"}
      <Partners />
    {:else if app.view === "avatars"}
      <Avatars />
    {:else if app.view === "settings"}
      <Settings />
    {:else}
      <Home />
    {/if}
  </main>
</div>

<!-- Easter egg: stretch the window wide and someone peeks in from the corner. -->
<img class="peek" src="/pooky.webp" alt="" aria-hidden="true" width="400" height="400" draggable="false" />

<WhatsNew />
<ConfirmDialog />
<Toasts />

<style>
  /* Tucked below the window until it leaves a wide empty gap beside the
     content; it ducks back down (and fades) as soon as the window narrows. */
  .peek {
    position: fixed;
    left: 8px;
    bottom: 0;
    width: clamp(190px, calc((100vw - 620px) / 2), 220px);
    height: auto;
    pointer-events: none;
    user-select: none;
    z-index: 0;
    opacity: 0;
    visibility: hidden;
    transform: translateY(105%);
    transition:
      transform 0.25s ease-in,
      opacity 0.2s ease-in,
      visibility 0s linear 0.25s;
  }
  @media (min-width: 1000px) and (min-height: 500px) {
    .peek {
      opacity: 1;
      visibility: visible;
      transform: translateY(0);
      transition:
        transform 0.7s cubic-bezier(0.2, 0.9, 0.3, 1.15) 0.3s,
        opacity 0.3s ease-out 0.3s,
        visibility 0s;
    }
  }
  .shell {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  .link {
    position: relative;
  }
  .title-row {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .beta-btn {
    background: none;
    border: 0;
    padding: 0;
    box-shadow: none;
    cursor: pointer;
    font: inherit;
  }
  .pill.beta {
    background: color-mix(in srgb, var(--accent-2) 24%, var(--bg-2));
    color: var(--accent-2);
  }
  .privacy {
    background: none;
    border: 0;
    padding: 0;
    box-shadow: none;
    cursor: pointer;
    font: inherit;
  }
  .link-btn {
    background: none;
    border: 0;
    padding: 0;
    cursor: pointer;
    font: inherit;
  }
  .link-pop {
    display: none;
    position: absolute;
    right: 0;
    top: calc(100% + 6px);
    z-index: 50;
    width: max-content;
    max-width: min(320px, calc(100vw - 32px));
    padding: 10px 12px;
    border-radius: 12px;
    background: var(--bg-2);
    border: 1px solid var(--line);
    box-shadow: 0 8px 24px rgb(0 0 0 / 0.25);
  }
  .link:hover .link-pop,
  .link:focus-within .link-pop {
    display: block;
  }
  .top {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 16px 4px;
    max-width: 592px;
    width: 100%;
    margin: 0 auto;
  }
  .titles {
    display: flex;
    flex-direction: column;
    line-height: 1.15;
    min-width: 0;
  }
  .title {
    font-size: 1.1rem;
    user-select: none;
  }
  .wearing {
    background: none;
    color: var(--muted);
    padding: 0;
    font-size: 0.8rem;
    font-weight: 700;
    justify-content: flex-start;
    /* Long avatar names ("… （OwO Edition）") wrap instead of being cut off. */
    white-space: normal;
    text-align: left;
    overflow-wrap: anywhere;
  }
  .switching {
    color: var(--muted);
    font-size: 0.75rem;
  }
  .wearing:hover {
    color: var(--accent);
    transform: none;
  }
  .tabs {
    display: grid;
    grid-template-columns: repeat(5, 1fr);
    gap: 4px;
    max-width: 560px;
    width: calc(100% - 32px);
    margin: 6px auto 10px;
    background: var(--bg-3);
    border-radius: 999px;
    padding: 4px;
    position: relative;
  }
  /* The pill behind the chosen tab: it glides over when you pick another. */
  .glide {
    position: absolute;
    top: 4px;
    bottom: 4px;
    left: 4px;
    width: calc((100% - 8px - 16px) / 5);
    border-radius: 999px;
    background: var(--accent);
    box-shadow: var(--shadow);
    transform: translateX(calc(var(--i) * (100% + 4px)));
    transition: transform 0.32s cubic-bezier(0.34, 1.3, 0.5, 1);
  }
  @media (prefers-reduced-motion: reduce) {
    .glide {
      transition: none;
    }
  }
  .tab {
    position: relative;
    background: transparent;
    color: var(--text);
    padding: 7px 4px;
    font-size: 0.85rem;
    gap: 4px;
    transition: transform 0.15s ease, color 0.2s ease;
  }
  /* The chosen tab sits on the accent pill. */
  .tab.on {
    color: var(--accent-text, #fff);
  }
  /* Something to fix (Settings > Troubleshooting): a yellow outline, or a
     yellow dot while it's the open tab (an outline clashes with the pill). */
  .tab.warn:not(.on) {
    box-shadow: inset 0 0 0 2px var(--warn);
    border-radius: 999px;
  }
  .tab.warn.on::after {
    content: "";
    position: absolute;
    top: 3px;
    right: 6px;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--warn);
    box-shadow: 0 0 0 2px var(--bg-2);
  }
  /* Something new on Home: an accent outline that gently pulses. */
  .tab.news {
    box-shadow: inset 0 0 0 2px var(--accent);
    border-radius: 999px;
    animation: news 1.6s ease-in-out infinite;
  }
  @keyframes news {
    50% {
      box-shadow: inset 0 0 0 2px transparent;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .tab.news {
      animation: none;
    }
  }
  /* The tab under the mouse grows a little; with none hovered, the chosen one does. */
  .tab:hover,
  .tab:focus-visible,
  .tabs:not(:has(.tab:hover)) .tab.on {
    transform: scale(1.1);
  }
  @media (prefers-reduced-motion: reduce) {
    .tab {
      transition: none;
    }
  }
  main {
    flex: 1;
    overflow-y: auto;
  }
  .loading {
    display: grid;
    place-items: center;
    height: 100%;
    color: var(--muted);
    font-weight: 700;
  }
  @media (max-width: 420px) {
    .tab span {
      display: none;
    }
  }
</style>
