<script lang="ts">
  import { app, errorToast } from "../lib/app.svelte";
  import { api } from "../lib/api";
  import { busiest, HOUR_MS, kickBins, kickHours, offStretches, partnerBars, pickSession, runs, smoothPath, wakeWindows, type KickHour } from "../lib/kicks";
  import type { KickChartStyle, Pregnancy, Settings } from "../lib/types";

  // Belly activity this VRChat session while you wear the avatar, else its
  // last session with kicks, as a line, dots or bars (picked here). No such
  // session: the 24 hours up to its last kick (or now).
  let { p, worn = true }: { p: Pregnancy; worn?: boolean } = $props();

  const STYLES: { k: KickChartStyle; name: string }[] = [
    { k: "line", name: "Line" },
    { k: "dots", name: "Dots" },
    { k: "bars", name: "Bars" },
  ];
  const style = $derived<KickChartStyle>(app.data?.settings.kickChart ?? "line");

  async function pickStyle(k: KickChartStyle) {
    if (!app.data || k === style) return;
    const s = { ...($state.snapshot(app.data.settings) as Settings), kickChart: k };
    try {
      await api.saveSettings(s);
      app.data.settings.kickChart = k;
    } catch (e) {
      errorToast(e);
    }
  }

  const session = $derived.by(() => {
    const st = app.status;
    const since = st?.vrchatSinceMs ?? null;
    const current = since ? { sinceMs: since, untilMs: st?.vrchatUntilMs ?? null } : null;
    return pickSession(p.kicks ?? [], st?.vrchatRuns ?? [], current, !!st?.vrchatRunning, worn, app.now);
  });
  const live = $derived(!!session?.live);
  const view = $derived.by(() => {
    const kicks = p.kicks ?? [];
    if (!session) {
      const to = worn ? app.now : (kicks.at(-1)?.timeMs ?? app.now);
      const bins = kickHours(kicks, to);
      return { bins, binMs: HOUR_MS, from: null, start: bins[0].startMs, to, endsNow: to === app.now };
    }
    const b = kickBins(kicks, session.fromMs, session.toMs);
    return { ...b, from: session.fromMs, start: b.bins[0].startMs, to: session.toMs, endsNow: live };
  });
  const hours = $derived(view.bins);
  const top = $derived(Math.max(1, ...hours.map((h) => h.total)));
  const total = $derived(hours.reduce((s, h) => s + h.total, 0));
  const peak = $derived(busiest(hours));
  const when = $derived(!view.from ? "in 24 h" : live ? "this session" : "last session");
  // A time, with the day when it isn't today.
  const dayFmt = new Intl.DateTimeFormat(undefined, { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" });
  const at = (ms: number) => (new Date(ms).toDateString() === new Date(app.now).toDateString() ? timeFmt : dayFmt).format(ms);
  const shown = $derived((p.kicks ?? []).filter((k) => k.timeMs >= (view.from ?? view.start) && k.timeMs <= view.to));
  let picked = $state<number | null>(null);

  // Drawing area, in pixels (the chart is as wide as the card).
  let width = $state(320);
  const end = $derived(view.start + hours.length * view.binMs);
  const awake = $derived(wakeWindows(p.wakes ?? [], view.start, Math.min(end, Math.max(view.to, app.now))));
  // The top lane holds the wake-up marks, so they never cover the line or the count.
  const LANE = $derived(awake.length ? 14 : 0);
  const TOP = $derived(LANE + 24);
  const H = $derived(104 + LANE);
  const BASE = $derived(H - 8);
  const xAt = (ms: number) => ((ms - view.start) / (end - view.start)) * width;
  const bw = $derived(width / hours.length);
  const cx = (i: number) => bw * (i + 0.5);
  const yOf = (n: number) => BASE - (n / top) * (BASE - TOP);
  const points = $derived(hours.map((h, i) => [cx(i), yOf(h.total)] as [number, number]));
  // The line runs edge to edge: level out to the sides from the first and last bar.
  const edge = (pts: [number, number][]): [number, number][] => [[0, pts[0][1]], ...pts, [width, pts.at(-1)![1]]];
  const line = $derived(smoothPath(edge(points)));
  // The line's bands, stacked from the floor: little, then strong, then big on top.
  const close = (d: string) => `${d} L${width},${BASE} L0,${BASE} Z`;
  const bands = $derived([
    { k: "extreme", d: close(line) },
    { k: "strong", d: close(smoothPath(edge(hours.map((h, i) => [cx(i), yOf(h.weak + h.strong)])))) },
    { k: "weak", d: close(smoothPath(edge(hours.map((h, i) => [cx(i), yOf(h.weak)])))) },
  ]);
  // Bars: one section per strength, little at the bottom.
  const barW = $derived(Math.max(3, Math.min(12, bw - 3)));
  const sections = (h: KickHour) => {
    let y = BASE;
    return (["weak", "strong", "extreme"] as const)
      .filter((k) => h[k])
      .map((k) => {
        const hgt = (h[k] / top) * (BASE - TOP);
        y -= hgt;
        return { k, y, h: hgt };
      });
  };

  // Dots: each kick sits a little above or below the track, the same way every time.
  const R = { weak: 4, strong: 6, extreme: 8.5 } as const;
  const jitter = (t: number) => ((((t / 1000) * 2654435761) % 1000) / 1000 - 0.5) * 2;
  // Soda-pop entrance: kicks from all over the row rise together in a few
  // random waves, each a little ragged (picked from the kick's time, so the
  // same every time).
  const waves = $derived(Math.min(7, Math.max(3, Math.ceil(shown.length / 5))));
  const fizz = (t: number) => {
    const h = Math.imul(Math.floor(t / 1000) | 0, 2654435761) >>> 0;
    return ((h >>> 16) % waves) * 150 + ((h >>> 4) % 90);
  };

  // The selection glides between stretches; it slides up when it appears and
  // back down when it goes (staying where it was, so it doesn't drift).
  let lastPick = $state(0);
  let glide = $state(false);
  const pickShown = $derived(picked !== null && !!hours[picked]);
  function pick(i: number) {
    glide = picked !== null;
    picked = picked === i ? null : i;
    if (picked !== null) lastPick = picked;
  }

  const hourFmt = new Intl.DateTimeFormat(undefined, { hour: "numeric" });
  const timeFmt = new Intl.DateTimeFormat(undefined, { hour: "numeric", minute: "2-digit" });
  const fmt = (ms: number) => (view.binMs < HOUR_MS || new Date(ms).getMinutes() ? timeFmt : hourFmt).format(ms);
  const span = (h: KickHour) => `${fmt(h.startMs)} – ${fmt(h.startMs + view.binMs)}`;
  const plural = (n: number, w: string) => `${n} ${w}${n === 1 ? "" : "s"}`;
  // Axis labels: a few evenly spaced bars (just the first on a short session).
  const ticks = $derived(hours.length >= 8 ? [0, 1, 2, 3].map((q) => Math.round((q * hours.length) / 4)) : [0]);
  const barWord = $derived(view.binMs >= HOUR_MS ? (view.binMs === HOUR_MS ? "hour" : `${view.binMs / HOUR_MS} hours`) : `${view.binMs / 60_000} minutes`);
  const label = $derived(view.from ? (live ? "Current session" : "Last session") : view.endsNow ? "Last 24 hours" : "Last kicks");

  // What made the baby busier: your partner being there (if that's on), and
  // being woken up by a WooHoo.
  const together = $derived(
    app.data?.settings.kicksWithPartner ? partnerBars(shown, view.start, view.binMs, hours.length) : hours.map(() => false),
  );
  const partnerRuns = $derived(runs(together));
  // Not wearing it (or VRChat not linked): greyed out, so an empty stretch isn't a puzzle.
  const off = $derived(offStretches(p.worn ?? [], view.start, Math.min(end, view.to), worn && !!app.status?.vrchatRunning));
  const offIn = (h: KickHour) => {
    const a = h.startMs, b = Math.min(h.startMs + view.binMs, view.to);
    const covered = off.reduce((s, o) => s + Math.max(0, Math.min(b, o.toMs) - Math.max(a, o.fromMs)), 0);
    return b > a && covered >= (b - a) / 2;
  };
  const wokenIn = (h: KickHour) => awake.some((w) => w.fromMs < h.startMs + view.binMs && w.toMs > h.startMs);

  function detail(i: number): string {
    const h = hours[i];
    const why = [offIn(h) && "not wearing it", together[i] && "partner here", wokenIn(h) && "woken by a WooHoo"].filter(Boolean).map((w) => ` · ${w}`).join("");
    if (!h.total) return `${span(h)}: no kicks${why}`;
    const parts = [h.extreme && `${h.extreme} big`, h.strong && `${h.strong} strong`, h.weak && `${h.weak} little`].filter(Boolean);
    return `${span(h)}: ${plural(h.total, "kick")} (${parts.join(", ")})${why}`;
  }
  const marked = $derived(picked !== null && hours[picked] ? picked : peak ? hours.indexOf(peak) : -1);
</script>

<div class="chart-wrap">
  <div class="head small">
    <strong>{label}</strong>
    {#if view.from}
      <span class="muted">· {live ? `since ${at(view.from)}` : `${at(view.from)} – ${timeFmt.format(view.to)}`}</span>
    {:else if !view.endsNow}
      <span class="muted">· until {at(view.to)}</span>
    {/if}
    {#if live}<span class="live" title="VRChat is running"></span>{/if}
    <span class="grow"></span>
    <div class="styles" role="radiogroup" aria-label="Chart style">
      {#each STYLES as s (s.k)}
        <button class:on={style === s.k} role="radio" aria-checked={style === s.k} onclick={() => pickStyle(s.k)}>{s.name}</button>
      {/each}
    </div>
  </div>

  <div class="plot" bind:clientWidth={width}>
    <svg {width} height={H} role="group" aria-label="Kicks per {barWord}, {label.toLowerCase()}">
      <defs>
        <!-- Soft glows: partner time rises from the floor, wake-ups fall from the top. -->
        <linearGradient id="kc-partner-{p.id}" x1="0" y1="1" x2="0" y2="0">
          <stop offset="0" class="stop-partner" stop-opacity="0.32" />
          <stop offset="0.75" class="stop-partner" stop-opacity="0" />
        </linearGradient>
        <pattern id="kc-off-{p.id}" width="6" height="6" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
          <rect width="6" height="6" class="off-bg" />
          <line x1="0" y1="0" x2="0" y2="6" class="off-line" />
        </pattern>
        <linearGradient id="kc-wake-{p.id}" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" class="stop-wake" stop-opacity="0.2" />
          <stop offset="0.55" class="stop-wake" stop-opacity="0" />
        </linearGradient>
      </defs>
      {#each [0.25, 0.5, 0.75] as g}<line class="grid" x1="0" x2={width} y1={BASE - g * (BASE - TOP)} y2={BASE - g * (BASE - TOP)} />{/each}
      <line class="base" x1="0" x2={width} y1={BASE} y2={BASE} />
      <!-- Not wearing it: soft stripes behind everything. -->
      {#each off as o (o.fromMs)}
        <rect class="off" x={xAt(o.fromMs)} y={LANE} width={Math.max(2, xAt(o.toMs) - xAt(o.fromMs))} height={BASE - LANE} rx="6" fill="url(#kc-off-{p.id})" />
      {/each}
      <!-- Your partner was there: a soft glow and a ribbon under those stretches. -->
      {#each partnerRuns as [a, b] (a)}
        {@const x = a * bw + 2}
        {@const wide = Math.max(3, (b - a + 1) * bw - 4)}
        <rect class="together-glow" {x} y={LANE} width={wide} height={BASE - LANE} rx="8" fill="url(#kc-partner-{p.id})" />
        <rect class="together" {x} y={BASE + 2.5} width={wide} height="4" rx="2" />
      {/each}
      <g class="pick-x" class:glide style="transform:translateX({Math.min(lastPick, hours.length - 1) * bw}px)">
        <rect class="pick" class:on={pickShown} x="0" y="0" width={bw} height={H} rx="8" />
      </g>

      {#key style}
        {#if style === "line"}
          {#each bands as b (b.k)}<path class="band {b.k} rise" d={b.d} />{/each}
          {#key hours.length}<path class="stroke draw" d={line} pathLength="1" />{/key}
          {#if marked >= 0}<g class="follow" style="transform:translate({cx(marked)}px,{yOf(hours[marked].total)}px)"><circle class="pt" r="4.5" /></g>{/if}
          {#if live}<circle class="now" cx={width - 7} cy={points.at(-1)![1]} r="5" />{/if}
        {:else if style === "dots"}
          <line class="track" x1="0" x2={width} y1={(BASE + TOP) / 2} y2={(BASE + TOP) / 2} />
          {#each shown as k, i (k.timeMs)}
            <circle
              class="kick bubble-up {k.strength}"
              style="animation-delay:{fizz(k.timeMs)}ms"
              cx={xAt(k.timeMs)}
              cy={(BASE + TOP) / 2 + jitter(k.timeMs) * (k.strength === "weak" ? 26 : 18)}
              r={R[k.strength]}
            />
          {/each}
          {#if live}<circle class="now" cx={width - 3} cy={(BASE + TOP) / 2} r="3.5" />{/if}
        {:else}
          {#each hours as h, i (h.startMs)}
            {#if h.total}
              <g class="bounce" style="animation-delay:{Math.min(i * 30, 700)}ms">
                <clipPath id="kc-{p.id}-{i}"><rect x={cx(i) - barW / 2} y={yOf(h.total)} width={barW} height={BASE - yOf(h.total)} rx={barW / 2} /></clipPath>
                <g clip-path="url(#kc-{p.id}-{i})">
                  {#each sections(h) as s (s.k)}
                    {@const gap = s.y > yOf(h.total) + 0.5 ? 1.5 : 0}
                    <rect class="seg {s.k}" x={cx(i) - barW / 2} y={s.y + gap} width={barW} height={Math.max(0, s.h - gap)} />
                  {/each}
                </g>
              </g>
            {:else}
              <circle class="rest" cx={cx(i)} cy={BASE - 3} r="1.6" />
            {/if}
          {/each}
        {/if}
      {/key}

      <!-- Woken by a WooHoo: a warm glow falling over the busy 15 minutes, a gold cap in the top lane, a heart where it started. -->
      {#each awake as w (w.atMs)}
        {@const x = xAt(w.fromMs)}
        {@const wide = Math.max(3, xAt(w.toMs) - x)}
        <rect class="awake" {x} y={LANE} width={wide} height={BASE - LANE} rx="6" fill="url(#kc-wake-{p.id})" />
        <rect class="awake-cap" {x} y={LANE - 5} width={wide} height="4" rx="2" />
        {#if w.atMs >= view.start}
          {@const hx = Math.min(width - 8, Math.max(8, xAt(w.atMs)))}
          <g class="woke" style="transform:translate({hx}px,{LANE - 3}px)">
            <circle r="7.5" class="woke-bg" />
            <text y="3.5">💗</text>
          </g>
        {/if}
      {/each}

      {#if marked >= 0 && style !== "dots"}
        {@const bx = Math.min(width - 12, Math.max(12, cx(marked)))}
        {@const by = yOf(hours[marked].total) - 15}
        <g class="follow" style="transform:translate({bx}px,{by}px)">
          <rect class="bubble" x="-11" y="-8" width="22" height="14" rx="7" />
          <text class="bubble-text" x="0" y="2.5">{hours[marked].total}</text>
        </g>
      {/if}

      {#each hours as h, i (h.startMs)}
        <rect class="hit" role="button" tabindex="-1" aria-label={detail(i)} x={i * bw} y="0" width={bw} height={H}
          onclick={() => pick(i)} onkeydown={() => {}}><title>{detail(i)}</title></rect>
      {/each}
    </svg>
    <div class="axis muted" aria-hidden="true">
      {#each ticks as i}<span style="left:{(i / hours.length) * 100}%">{fmt(hours[i].startMs)}</span>{/each}
      {#if hours.length > 2}<span class="end">{view.endsNow ? "now" : fmt(view.to)}</span>{/if}
    </div>
  </div>

  <p class="small summary">
    {#if picked !== null && hours[picked]}
      {detail(picked)}
    {:else if peak}
      {plural(total, "kick")} {when} · busiest {span(peak)}
    {:else if live}
      No kicks yet this session.
    {:else}
      No kicks {view.from ? "last session" : view.endsNow ? "in the last 24 hours" : "yet"}.
    {/if}
  </p>
  <div class="legend muted small" aria-hidden="true">
    <span class="key"><i class="weak"></i>little</span><span class="key"><i class="strong"></i>strong</span><span class="key"><i class="extreme"></i>big</span>
    {#if partnerRuns.length || awake.length || off.length}
      <span class="why">
        {#if off.length}<span class="key"><i class="bar off"></i>not wearing it</span>{/if}
        {#if partnerRuns.length}<span class="key"><i class="bar together"></i>💞 partner here</span>{/if}
        {#if awake.length}<span class="key"><i class="bar awake"></i>💗 woken by a WooHoo</span>{/if}
      </span>
    {/if}
  </div>
  <p class="note muted small">{off.length ? "Striped: you weren't wearing this avatar (or its group). Other quiet stretches: baby was resting." : view.from ? "Quiet stretches: baby was resting." : "Quiet hours: you weren't in VRChat, or baby was resting."} Tap the chart to see why.</p>
</div>

<style>
  .chart-wrap {
    margin-top: 12px;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-bottom: 8px;
  }
  .live {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--accent);
    box-shadow: 0 0 0 0 color-mix(in srgb, var(--accent) 60%, transparent);
    animation: ping 2s ease-out infinite;
  }
  @keyframes ping {
    70% {
      box-shadow: 0 0 0 6px transparent;
    }
    100% {
      box-shadow: 0 0 0 0 transparent;
    }
  }
  .styles {
    display: flex;
    gap: 2px;
    padding: 2px;
    border-radius: 999px;
    background: var(--bg);
  }
  .styles button {
    min-width: 28px;
    height: 22px;
    padding: 0 6px;
    border: none;
    box-shadow: none;
    border-radius: 999px;
    background: transparent;
    color: var(--muted, inherit);
    font-size: 0.72rem;
    font-weight: 800;
    line-height: 1;
    cursor: pointer;
  }
  .styles button.on {
    background: var(--accent);
    color: var(--bg);
  }
  .plot {
    padding: 4px 0 6px;
    border-radius: 16px;
    background: var(--bg);
    overflow: hidden;
  }
  svg {
    display: block;
  }
  .grid {
    stroke: color-mix(in srgb, var(--text) 7%, transparent);
  }
  .base {
    stroke: color-mix(in srgb, var(--text) 14%, transparent);
  }
  /* The selection: glides sideways between stretches, slides up to appear and down to go. */
  .pick-x.glide {
    transition: transform 0.35s cubic-bezier(0.22, 1, 0.36, 1);
  }
  .pick {
    fill: color-mix(in srgb, var(--accent) 12%, transparent);
    opacity: 0;
    transform: translateY(100%);
    transform-box: fill-box;
    transition:
      transform 0.3s cubic-bezier(0.22, 1, 0.36, 1),
      opacity 0.25s ease;
  }
  .pick.on {
    opacity: 1;
    transform: none;
  }
  /* The count bubble and the line's dot follow the selection. */
  .follow {
    transition: transform 0.35s cubic-bezier(0.22, 1, 0.36, 1);
  }
  .hit {
    fill: transparent;
    cursor: pointer;
    outline: none;
  }
  /* Line bands: solid soft tones so the stacked layers don't blend. */
  .band.weak {
    fill: color-mix(in srgb, color-mix(in srgb, var(--accent) 45%, var(--text)) 55%, var(--bg));
  }
  .band.strong {
    fill: color-mix(in srgb, var(--accent-2) 65%, var(--bg));
  }
  .band.extreme {
    fill: color-mix(in srgb, var(--accent) 75%, var(--bg));
  }
  .rise {
    transform-box: fill-box;
    transform-origin: bottom;
    animation: rise 0.7s ease-out both;
  }
  .band.strong.rise {
    animation-delay: 0.08s;
  }
  .band.weak.rise {
    animation-delay: 0.16s;
  }
  @keyframes rise {
    from {
      transform: scaleY(0);
      opacity: 0;
    }
  }
  .stroke {
    fill: none;
    stroke: var(--accent);
    stroke-width: 2.4;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .draw {
    stroke-dasharray: 1;
    animation: draw 0.9s ease-out both;
  }
  @keyframes draw {
    from {
      stroke-dashoffset: 1;
    }
    to {
      stroke-dashoffset: 0;
    }
  }
  .pt {
    fill: var(--accent);
    stroke: var(--bg);
    stroke-width: 2;
  }
  .now {
    fill: #fff;
    stroke: var(--accent);
    stroke-width: 2;
  }
  .track {
    stroke: color-mix(in srgb, var(--text) 12%, transparent);
    stroke-width: 2;
    stroke-linecap: round;
  }
  /* Dots fizz up from the floor in clusters (see `fizz`), wobbling a little, and settle. */
  .bubble-up {
    transform-box: fill-box;
    transform-origin: center;
    animation: bubble-up 0.6s both;
  }
  /* Rise, pop a little past the spot, then a small bounce to settle. */
  @keyframes bubble-up {
    0% {
      transform: translateY(50px) scale(0.4);
      opacity: 0;
      animation-timing-function: cubic-bezier(0.33, 1, 0.68, 1);
    }
    30% {
      opacity: 1;
    }
    52% {
      transform: translateY(-5px) scale(1.15);
      animation-timing-function: ease-in-out;
    }
    76% {
      transform: translateY(1.5px) scale(0.95);
      animation-timing-function: ease-in-out;
    }
    100% {
      transform: none;
    }
  }
  /* Bars spring up from the floor. */
  .bounce {
    transform-box: fill-box;
    transform-origin: bottom;
    animation: bounce 0.65s both;
  }
  @keyframes bounce {
    0% {
      transform: scaleY(0);
      animation-timing-function: ease-out;
    }
    55% {
      transform: scaleY(1.15);
      animation-timing-function: ease-in-out;
    }
    78% {
      transform: scaleY(0.94);
    }
    100% {
      transform: scaleY(1);
    }
  }
  .kick.weak,
  .seg.weak,
  .legend .weak {
    fill: color-mix(in srgb, var(--accent) 45%, var(--text));
    background: color-mix(in srgb, var(--accent) 45%, var(--text));
  }
  .kick.strong,
  .seg.strong,
  .legend .strong {
    fill: var(--accent-2);
    background: var(--accent-2);
  }
  .kick.extreme,
  .seg.extreme,
  .legend .extreme {
    fill: var(--accent);
    background: var(--accent);
  }
  .rest {
    fill: color-mix(in srgb, var(--text) 20%, transparent);
  }
  /* What made the baby busier: a warm glow while woken by a WooHoo, a ribbon while your partner was there. */
  .stop-wake {
    stop-color: #ffd27a;
  }
  .stop-partner {
    stop-color: color-mix(in srgb, var(--accent) 50%, var(--accent-2));
  }
  /* Not wearing it: soft grey stripes. */
  .off {
    pointer-events: none;
    animation: fade-in 0.5s ease-out both;
  }
  .off-bg {
    fill: color-mix(in srgb, var(--text) 4%, transparent);
  }
  .off-line {
    stroke: color-mix(in srgb, var(--text) 12%, transparent);
    stroke-width: 2;
  }
  .legend i.bar.off {
    background: repeating-linear-gradient(45deg, color-mix(in srgb, var(--text) 30%, transparent) 0 2px, transparent 2px 4px);
  }
  .awake,
  .together-glow {
    pointer-events: none;
    animation: fade-in 0.7s ease-out both;
  }
  .awake-cap,
  .legend .awake {
    fill: #ffd27a;
    background: #ffd27a;
  }
  .awake-cap {
    pointer-events: none;
    transform-box: fill-box;
    transform-origin: left;
    animation: grow-right 0.6s cubic-bezier(0.22, 1, 0.36, 1) both;
  }
  .woke {
    font-size: 9px;
    text-anchor: middle;
    pointer-events: none;
  }
  .woke circle,
  .woke text {
    transform-box: fill-box;
    transform-origin: center;
    animation: heart-pop 0.5s cubic-bezier(0.3, 1.6, 0.5, 1) 0.35s both;
  }
  .woke-bg {
    fill: var(--bg);
    stroke: #ffd27a;
    stroke-width: 1.5;
  }
  @keyframes heart-pop {
    from {
      transform: scale(0);
    }
  }
  .together,
  .legend .together {
    fill: color-mix(in srgb, var(--accent) 50%, var(--accent-2));
    background: color-mix(in srgb, var(--accent) 50%, var(--accent-2));
  }
  .together {
    transform-box: fill-box;
    transform-origin: left;
    animation: grow-right 0.6s cubic-bezier(0.22, 1, 0.36, 1) both;
  }
  @keyframes fade-in {
    from {
      opacity: 0;
    }
  }
  @keyframes grow-right {
    from {
      transform: scaleX(0);
    }
  }
  .bubble {
    fill: var(--accent);
  }
  .bubble-text {
    fill: var(--bg);
    font-size: 9.5px;
    font-weight: 800;
    text-anchor: middle;
  }
  .axis {
    position: relative;
    height: 14px;
    margin: 2px 8px 0;
    font-size: 0.68rem;
    font-weight: 700;
  }
  .axis span {
    position: absolute;
    top: 0;
  }
  .axis .end {
    right: 0;
  }
  .summary {
    margin: 8px 0 4px;
    font-weight: 700;
  }
  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 6px;
    align-items: center;
  }
  .key {
    padding: 1px 8px 1px 6px;
    border-radius: 999px;
    background: var(--bg);
  }
  .legend i {
    display: inline-block;
    width: 9px;
    height: 9px;
    border-radius: 50%;
    margin-right: 4px;
    vertical-align: -1px;
  }
  /* Partner and wake-up keys: a short ribbon, like on the chart, after a little gap. */
  .why {
    display: contents;
  }
  .why .key:first-child {
    margin-left: 8px;
  }
  .legend i.bar {
    width: 14px;
    height: 4px;
    border-radius: 2px;
    vertical-align: 2px;
  }
  .note {
    margin: 4px 0 0;
  }
  @media (prefers-reduced-motion: reduce) {
    .live,
    .draw,
    .rise,
    .bubble-up,
    .bounce,
    .off,
    .awake,
    .awake-cap,
    .woke circle,
    .woke text,
    .together-glow,
    .together {
      animation: none;
    }
    .pick-x.glide,
    .pick,
    .follow {
      transition: none;
    }
  }
</style>
