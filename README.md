# Pregnancy OSC

A small, cute desktop app that runs your avatar's pregnancy from outside VRChat. It's the free companion app for the **[VRChat Pregnancy System](https://vrc-pregnancy.com)** (Preg Sys), which your avatar needs: the app drives it and does nothing on its own.

🌐 **[vrc-pregnancy.com](https://vrc-pregnancy.com)**: what Preg Sys is, the demo avatar, where to buy it, [your package for VCC](https://vrc-pregnancy.com/get), and [support](https://vrc-pregnancy.com/social).

What the app does:

1. **Overrides the avatar's own counter.** The app writes the belly size over OSC, so it's in charge while it runs.
2. **Speed and progress.** See the week, percent and time left. Pick real time, 1 day = 1 week, 1 hour = 1 week or a custom length. Pause, or jump to a week.
3. **WooHoos and fertility.** A WooHoo in-game (SPS sockets, or your own SPS plug if you turn that on) starts a wait to find out. You pick which hole and plug types count, and fix any oddly named ones per avatar. A fertility cycle decides the odds, or fertile hours you pick for every day (like 20:00 to 23:00); the fertile window glows deeper pink towards the peak. Twins and more can happen.
4. **Other parent.** If it was just the two of you in the instance, the app guesses who you're pregnant by. Otherwise it lists who was in the instance at conception, and you pick (or type a name, or roll 🎲).
5. **Movement.** Kicks on your avatar from week 16, and a chart of this VRChat session (or, for an avatar you're not wearing, its last session with kicks) as a line, dots or bars. Stretches when you weren't wearing the avatar (or one in its group) are striped, so empty space isn't a puzzle. Tap it to see that stretch. Every baby has its own personality (sleepy to bouncy) and busy or quiet spells, and giving or receiving while pregnant wakes it up for a while.
6. **Journal.** A timeline of each pregnancy, with your own notes:
   - Scans at weeks 8, 12, 20 and 36: made-up, toony and blurry (nobody can tell the species), each baby circled, with fake readouts like a real screen (your name, due date, weight, heart rate, girl or boy).
   - Rare weeks bring surprises: a wave at the camera, a yawn, hiccups, a high five between twins, cravings.
   - Moments from how you play: lots of kicks with the other parent around (with their profile picture), late-night kicks, kicks in lots of worlds.
   - Tap any picture to copy or save it.
7. **Partners.** WooHoos, pregnancies and kids with everyone you've been with, and who you're pregnant with right now. **💞 My partners** sit at the top: add them with ＋ Add partner, or 💞 Make partner on anyone listed. With **Only my partners** on (Settings > Detecting WooHoos), a WooHoo with anyone else stays in the history as "Not a partner" and starts nothing.
8. **Avatars.** One pregnancy on every avatar, or one each. Put avatars in groups (shown like folders on a phone) to share a pregnancy.
9. **Me.** Your stats, a calendar of everything that happened, and achievements, with a share card to show them off.
10. **Feel it** (optional, off until you turn it on). Feel kicks, contractions, the water breaking and the birth: on your toys through [OscGoesBrrr](https://github.com/OscToys/OscGoesBrrr) (nothing to add to your avatar), as a thump-and-squirm on your SteamVR controllers (uses more controller battery), or on a PiShock or OpenShock, with hard safety limits. **At your own risk:** read the [Feel it guide](docs/feel-it.md) first, with step-by-step OGB setup.

That's it for now. More gets added step by step. Built but parked features (x-ray belly, species, Gene Lab, the old scans and journal pages) are in [later/](later/README.md).

- **Stack:** Tauri 2 (Rust) + Svelte 5 + TypeScript
- **Platforms:** Windows and Linux (AppImage, .deb; VRChat through Proton). On Linux everything works as on Windows: SteamVR controllers and tracking (native SteamVR), XSOverlay notifications, and shocker keys kept in your keyring (KWallet or GNOME Keyring). Linux is less tested; please report what you find.

The pregnancy is stored as a **start time**, never a current size, so it's right whenever you open the app.

<table>
  <tr>
    <td><img src="docs/screenshots/home.png" alt="Home: twins at week 23, due date, Hide belly and the other parent" width="280"></td>
    <td><img src="docs/screenshots/me.png" alt="Me: your stats and the calendar" width="280"></td>
    <td><img src="docs/screenshots/partners.png" alt="Partners: your partners at the top, with WooHoos, pregnancies and kids" width="280"></td>
  </tr>
  <tr>
    <td align="center"><b>Home</b></td>
    <td align="center"><b>Me</b></td>
    <td align="center"><b>Partners</b></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/avatars.png" alt="Avatars: one pregnancy per avatar, groups shown as folders" width="280"></td>
    <td><img src="docs/screenshots/settings.png" alt="Settings: VRChat link, Safety, Chatbox, Detecting WooHoos and more" width="280"></td>
    <td><img src="docs/screenshots/privacy.png" alt="Privacy mode: everyone gets a made-up name and the 🙈 Private pill shows" width="280"></td>
  </tr>
  <tr>
    <td align="center"><b>Avatars</b></td>
    <td align="center"><b>Settings</b></td>
    <td align="center"><b>Privacy mode</b></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/feel-toys.png" alt="Feel it: toys through OGB, with the names to use in OGB" width="280"></td>
    <td><img src="docs/screenshots/feel-shockers.png" alt="Feel it: two shockers, each set to what it feels" width="280"></td>
    <td><img src="docs/screenshots/feel-shocks.png" alt="Feel it: shocks only for big moments, armed each run, with limits" width="280"></td>
  </tr>
  <tr>
    <td align="center"><b>Feel it: toys</b></td>
    <td align="center"><b>Feel it: shockers</b></td>
    <td align="center"><b>Feel it: limits</b></td>
  </tr>
</table>

---

## Install and run

### Windows (installer)
Download it from [vrc-pregnancy.com/app](https://vrc-pregnancy.com/app), or the `..._x64-setup.exe` from the newest [release](https://github.com/CukroTheOtter/pregnancy-osc/releases), and run it. It installs for your user only (no admin needed). After that the app updates itself: it checks at start-up, and **Settings > Updates** has an **Update now** button. It closes, updates and opens again, with its window open if it was before. Want new things early? Turn on **Try the next beta 🧪** there: you get the next [beta](docs/betas.md), and it turns itself off once that beta is out for everyone.

### Build it yourself

You need [Rust](https://rustup.rs), [Node.js LTS](https://nodejs.org) and, on Windows, the Visual Studio C++ Build Tools.

```bash
npm install
npx tauri dev      # run the app with live reload
npx tauri build --config src-tauri/tauri.local.json    # release build + installer
```

Linux also needs: `libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev build-essential`.

### Flatpak (Linux)
```bash
npx tauri build --bundles deb
flatpak-builder --user --install --force-clean build-dir packaging/flatpak/com.pregsys.companion.yml
flatpak run com.pregsys.companion
```
The manifest grants: network (OSC/OSCQuery), read-only access to the VRChat folder in the Proton prefix, SteamVR's config folder (for "Start with SteamVR") and the autostart folder. If your Steam lives elsewhere, pick the log folder in **Settings > VRChat logs**.

### Preview the UI in a browser
`npm run dev` and open http://localhost:1420. It uses a built-in demo backend (no OSC, no log reading), so you can try every screen.

---

## Connect to VRChat

1. In VRChat: Action Menu > Options > OSC > **Enabled**.
2. Start the app. It finds VRChat automatically (OSCQuery) and shows **VRChat linked**.
3. Your avatar needs a float for the belly (7 bits). The default name is `Pregnancy/Stage`. If yours is different, change it in **Settings > Advanced > Parameter names**. No code changes needed.

**Something not working?** See **[docs/troubleshooting.md](docs/troubleshooting.md)**.

**What each parameter does**, the sync cost, and how the "app active" flag and heartbeat work: **[docs/osc-parameters.md](docs/osc-parameters.md)**.

**Egg-laying sonas:** turn on 🥚 Eggs for an avatar to lay eggs that hatch later. See **[docs/eggs.md](docs/eggs.md)**.

**Minimum:** one float, 7 bits. **Everything:** 27 bits. The app-active flag and heartbeat are local (0 bits). **Settings > Advanced > Parameters** shows the Bits to set on each one in your avatar's VRC Expression Parameters.

---

## How it behaves

| Situation | What happens |
|---|---|
| VRChat not running | The app idles quietly. No OSC, no network. |
| VRChat starts | Links up, snaps the belly to the app's timeline. |
| Avatar switch | Snaps the belly on the new avatar. |
| Pregnancy paused | Lets go of the belly and extra size, so you can set them in-game. Kicks carry on (labor waits). |
| Kicks | From week 16, strong from 24, big from 32. The app sends 1 little, 2 strong, 3 big or 4 contraction to `Pregnancy/FetalMovement`, then 0. See [the parameters](docs/osc-parameters.md). |
| Baby count | `Pregnancy/BabyCount` has the real count from the start of a pregnancy, so the avatar can use it early. The app keeps it a surprise until about week 12. |
| Chatbox on (Settings) | Shows your own message in the chatbox when a pregnancy starts, pauses, resumes, stops, and more, then clears it. Can also always show your pregnancy status (and the other parent); by default not while your belly is hidden. |
| Public instance (Settings > Safety) | By default the belly is hidden and labor waits in Public and Group Public instances (pick any instance types). Your own Hide Belly isn't changed, so it's back as you left it in the next instance. Home's **Show here** shows it anyway until you leave. |
| VRChat's Safe Mode (Settings > Safety) | On by default: Safe Mode (the panic button, even from the loading screen) turns Hide Belly on, so the belly is hidden in any instance and stays hidden after Safe Mode ends, until you tap **Show** on Home or turn Hide Belly off in-game. Needs log reading. |
| A WooHoo (SPS sockets, or plugs with **Use SPS plugs** on; see Settings) | Starts the grace period (or a pregnancy right away with Fertility off) and guesses who it was from the log. With 2+ others around you pick who it was (or 🎲 Random); once you've WooHoo'd as many times in one instance as there are other people in it, it picks at random for you. With **Only my partners** on, only your 💞 partners count: someone else named doesn't count, and with nobody named it's your partners still in the instance (none: it doesn't count; one: them; more: you pick, and 🎲 Random picks among them). |
| Waiting to find out | The waiting card on Home has **Find out now** (after a confirm), and **We used protection**, which calls the wait off. Those WooHoos stay in the history as "Protected", not tries. |
| Exactly one other person in the instance, nobody left for 10 min | Other parent shown as **Guessed**, with confirm or change. |
| More people, or joins/leaves | Other parent **Unknown**, with a list of who was in that instance to pick from. |
| Eggs on for an avatar (Avatars) | Labor skips the water breaking (`Pregnancy/Labor` never sends 2), the eggs are laid, then hatch after a while (Settings > Labor and birth, 3 days by default; Home has **Hatch now**). See [docs/eggs.md](docs/eggs.md). |
| Feel it on (Settings) | Kicks, contractions, the water breaking and the birth play on your SteamVR controllers (a deep thud and uneven squirms, not a flat buzz), and/or go to OGB (OscGoesBrrr) for toys (with **Hold longer** and **Fade out** so short kicks aren't a blip): in OGB, on a toy, **Link To... > VRC Avatar Parameter** with `PregnancyOSC/All` (or `Kick`, `Contraction`, `Moment`). See the [Feel it guide](docs/feel-it.md). Nothing to add to the avatar. See [docs/osc-parameters.md](docs/osc-parameters.md#2e-sent-to-ogb-feel-it-not-to-vrchat). Shockers too (at your own risk): PiShock over the internet, a PiShock hub plugged in by USB (no internet), or OpenShock, as many as you like, each set to what it feels (kicks, contractions, big moments) and whether it may shock (off until allowed; the limits are shared by all). Kicks vibrate; shocks only for big moments you tick, armed each run, at most 50 intensity, 1 second, once a minute and 10 an hour. VRChat's Safe Mode stops it all (sends a stop over USB and OpenShock) and disarms shocks. |
| Twins and more, or past the due date (Settings > Belly) | The belly gets bigger through the SDK's Bigger Belly (`Pregnancy/BellyExtra`): twins a little, triplets more, quads the most (up to 4 babies; with litters, up to 8, and only babies over your usual litter size count). After the due date it keeps growing slowly: about a quarter of the rest by week 42, all of it 6 weeks past due. See [Extra size](docs/osc-parameters.md#extra-size). |
| Belly hidden (Hide Belly, Settings > Safety, or loading) | No kicks or contractions until it shows again (a paused pregnancy still kicks). |
| App closes | Sends the final belly value and releases the app-active flag. |

---

## Privacy

- VRChat logs are read **on this computer only** and never uploaded. Only display names, user IDs and avatar names are kept.
- No VRChat login, no accounts, no analytics. Normally the only network traffic is OSC/OSCQuery to VRChat on your own machine, plus an update check against this project's GitHub releases at start-up (with betas on, it also lists the releases on GitHub's API to find the newest beta).
- **Privacy mode** (Settings > Look) shows everyone with made-up names and blurred pictures, for streaming and screenshots. It only changes what's on screen, and turns on by itself while OBS, Streamlabs, XSplit, Twitch Studio, Bandicam, PRISM, Meld or LIV runs (hover the 🙈 pill to see why).
- **Optional:** "Show VRChat profile pictures" (off by default) loads each partner's public profile page on vrchat.com once, to get the same picture Discord shows in link previews. Pictures are shrunk and cached on your PC for a week.
- **Optional:** a shocker (Settings > Feel it, off by default). PiShock over the internet sends commands to `do.pishock.com` with your username, API key and share code; OpenShock to `api.openshock.app` (or your own OpenShock server) with your API token; PiShock USB stays on this PC. Those details are kept in `shocker.dat` in the data folder, encrypted with Windows' DPAPI (only your Windows account on this PC can read it), never in the save, backups or Copy details.
- Data lives in your user data folder , with a daily backup kept for a week.

---

## Project layout

```
app/
  config/osc-parameters.json   default parameter names (copied to your settings folder on first run)
  docs/osc-parameters.md       avatar-side parameter list and budget
  docs/eggs.md                 laying eggs and hatching (the avatar's Eggs switch)
  docs/feel-it.md              Feel it: toys (OGB), controllers and shockers, with the safety disclaimer
  crates/pregsys-core/         pure logic + tests: timeline, mapping, stage, driver, storage, log parser
  crates/pregsys-osc/          OSC send/receive, OSCQuery advertise + discovery
  crates/belly-cli/            command-line tool to test OSC by hand
  src-tauri/                   the desktop app (engine loop, tray, autostart, SteamVR, commands)
  src/                         the UI (Svelte): one view per tab in views/ (Home, Me, Partners, Avatars, Settings)
  later/                       parked features, ready to bring back
  packaging/flatpak/           Flatpak manifest, desktop file, metainfo
```

## Tests

```bash
cargo test --workspace   # Rust: timeline, mapping, stage, driver, storage, log parser (+ Windows/Proton fixtures), OSC
npm test                 # TypeScript: timeline, journal, scans, kick chart, baby personalities, avatars, fertility
npm run check            # type check the UI
```

### Debug mode (test in VRChat)
Tap the **Pregnancy OSC** title 5 times. A 🛠 Debug section appears at the bottom of Settings: pretend a WooHoo (random, pregnant, or not), turn on up to 3 test buddies (pretend partners in your instance), end the grace period now, jump the cycle to a day or the pregnancy to a week, send a kick or pretend giving (wakes the baby), and see live readouts of what's being sent. Tap 5 times again (or "Turn off") to hide it.

While debug mode is on, the app also writes a `debug` folder in your data folder: `state.json` (what it's thinking right now, updated every second) and `trace.jsonl` (what came in, what went out and why, up to about 10 MB in all). Both include your avatars' names and IDs, but not who's in your instance.

### Test without saving (`--no-save`)
Start the app with `--no-save` to test on your real data without keeping any of it:

```bash
pregsys-companion --no-save
```

It reads your data and mapping as usual, but nothing is changed on disk for that whole run: no saves, no daily backup, no change to starting with Windows or SteamVR. Pictures, the debug files and a copy of the mapping go to a `pregnancy-osc-no-save` folder in your temp folder instead. Everything you do is gone when the app closes.

Only one copy of the app runs at a time, so start it this way **before** anything else launches the app (such as VRChat auto-launching it). If the app is already running, close it first from the tray: a second launch just opens the running one, and the option is ignored.

### Test OSC by hand (`belly-cli`)
```bash
cargo run -p belly-cli -- --stage 0.5               # half belly
cargo run -p belly-cli -- --sweep 60                # grow 0 to full in a minute
cargo run -p belly-cli -- --sweep 60 --app-active   # also hold the app-active flag + heartbeat
cargo run -p belly-cli -- --query                   # list the avatar's parameters (OSCQuery)
cargo run -p belly-cli -- --listen 10               # print what VRChat sends
```

---

## Manual test checklist

**VRChat link** (VRChat running, OSC on)
- [ ] The top shows "Linked" within a few seconds.
- [ ] Start a pregnancy at "1 hour = 1 week" and use Adjust progress to jump to week 20: the belly jumps to about half.
- [ ] Move the belly in the VRChat menu: the app puts it back within a second (it re-sends the belly every second).
- [ ] Quit the app: the belly stays where it was (the avatar's own counter carries on).
- [ ] Close VRChat: the app goes back to "Waiting for VRChat".

**Speed and progress**
- [ ] Changing speed keeps the percent the same; only the time left changes.
- [ ] Pause, wait, resume: progress didn't move while paused.
- [ ] Close the app for a while and reopen: progress has moved on correctly.

**Partner**
- [ ] Alone with one person (nobody left in the last 10 minutes), then conception in-game: a pregnancy starts and they show as "Guessed". "That's right" confirms.
- [ ] With 2+ people: the list shows only people from that instance.
- [ ] "Someone else" with a typed name works. "Set to unknown" clears it.

**Startup**
- [ ] "Start when I log in" + "Start hidden in the tray" works.
- [ ] "Start with SteamVR" works (if not, enable it in SteamVR Settings > Startup / Shutdown > Choose Startup Overlay Apps).
- [ ] Launching the app twice focuses the existing window.

## What still needs testing

These couldn't be checked without real hardware or software:
- **In VRChat:** OSCQuery discovery, parameter writes, `/avatar/change`, and in-game conception.
- **Real VRChat logs:** the parser is built from known log lines plus made-up samples. Please send a few real lines (joins, leaves, avatar switches) from Windows and Proton so the fixtures can match reality.
- **Feel it:** tried on the author's own setup, but not on every controller, toy and shocker. Controller buzzing uses SteamVR Input (an action manifest written to the temp folder); toys go through OGB's own `PregnancyOSC/*` links; shockers use PiShock's HTTP `apioperate` and Serial API and OpenShock's `POST /2/shockers/control`. If yours doesn't work, please open an issue with which device and connection.
- **SteamVR autostart:** the manifest registration is standard, but where SteamVR stores the "autolaunch" setting isn't documented. There's a manual fallback (see the checklist).
- **Linux:** the AppImage and .deb are built with every release, and the OSC side, SteamVR library and keyring are tested on Ubuntu. Not yet tried with VRChat and a headset on Linux. VRChat's logs are found in Steam's usual folders and in your other Steam libraries; if not, pick the folder in **Settings > VRChat logs**.
- **Flatpak:** not built or run yet. The tray needs libayatana-appindicator, which the Flatpak runtime may not include; without it the app still works (closing the window quits).
