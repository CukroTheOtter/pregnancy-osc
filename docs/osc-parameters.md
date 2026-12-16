# OSC Parameters

What Pregnancy OSC reads and writes on your avatar, and what your avatar needs to provide.

The app never hardcodes parameter names. Every name lives in the mapping file **`config/osc-parameters.json`**. The app copies it to its settings folder on first run (Settings > OSC > "Open mapping file"). Change a `name` to match your avatar, or set it to `""` to turn that parameter off. No code changes needed.

- OSC address = `/avatar/parameters/<name>`, e.g. `/avatar/parameters/Pregnancy/Stage`.
- Each entry can list `aliases`: other names the same parameter may have (the app picks whichever the avatar has, using OSCQuery).
- The defaults are placeholders that match a standard Pregnancy System install.

---

## What each parameter does

The short version. Details, sync costs and edge cases are further down.

**Who sets it:** *App* = the app writes it, your avatar reacts. *Avatar* = you press it in your avatar's menu, the app reacts. *Both* = you set it in-game, the app remembers it.

### Belly

| Parameter | Type | Who sets it | What it does |
|---|---|---|---|
| `Pregnancy/Stage` | float, synced | App | **The belly size.** 0 = flat, 1 = full term. The app works it out from how far along you are and sends it about once a second. This is the only one your avatar must have. |
| `Pregnancy/BellyExtra` | float, synced | App | **Extra size on top of full term**, 0 to 1, for the SDK's Bigger Belly. Bigger for twins and more (twins 0.35, triplets 0.6, quads 0.8; with litters, by how many over the usual size), then growing slowly after the due date. See [Extra size](#extra-size). |
| `Pregnancy/HideBelly` | bool, synced | Both | **Hides the belly.** You toggle it in-game; the app remembers it and puts it back on every avatar you switch to, so the belly never pops up while a new avatar loads. |
| `Pregnancy/Visibility` | int, synced | You | **Who Sees It** (SDK 1.0.8): 0 everyone, 1 friends only, 2 only me. You set it in the avatar's menu; the app only remembers it and puts it back on every avatar you switch to. |

### App link (local, free)

| Parameter | Type | Who sets it | What it does |
|---|---|---|---|
| `Pregnancy/AppActive` | bool, local | App | **"The app is running."** On while the app is open, off when it closes. Tells the avatar to pause its own timer, random kicks and fertility, so the app is in charge. |
| `Pregnancy/AppHeartbeat` | bool, local | App | **"Still here."** Flips every second. If it stops flipping for 5 s (the app crashed), the avatar turns `AppActive` off itself and goes back to running on its own. |

### Buttons in the avatar's menu (local, free)

Found in the avatar's Settings > App Controls menu. These names can't be changed.

| Parameter | Type | Who sets it | What it does |
|---|---|---|---|
| `Pregnancy/Control/Start` | bool, local | Avatar | **Start** a pregnancy with the length saved in the app. From week 37, **hold 2 s** to start labor. |
| `Pregnancy/Control/Pause` | bool, local | Avatar | **Pause**, or resume if paused. |
| `Pregnancy/Control/Stop` | bool, local | Avatar | **Stop** the pregnancy. Hold for 2 s. Removes it as if it never happened (journal, keepsakes and the achievements only it earned go; its WooHoo stays as a try that didn't take). |

### Fertility, babies and kicks (all optional)

| Parameter | Type | Who sets it | What it does |
|---|---|---|---|
| `Pregnancy/FertileLevel` | int, synced | App | **How fertile you are right now.** 0 low, 1 medium, 2 high, 3 peak, from the cycle or the set hours (Settings > Fertility). Always 0 while pregnant or waiting. Use it for a fertility indicator. |
| `Pregnancy/Waiting` | bool, synced | App | **"Waiting to find out."** On during the grace period after a WooHoo, before the app reveals whether it took. |
| `Pregnancy/BabyCount` | int, synced | App | **How many babies.** The real count for the whole pregnancy (1 and up), even before the app shows it at week 12. 0 when not pregnant. |
| `Pregnancy/KickRequest` | int, local | App | **How hard to kick** (SDK 1.0.8 and later). 1 little, 2 strong, 3 big, **4 a contraction**, then back to 0 after 1.5 s (a contraction: 30 s). The avatar picks the kick itself and puts it on `FetalMovement`. Kicks start at week 16, strong from 24, big from 32. |
| `Pregnancy/FetalMovement` | int, synced | App or avatar | **The kick everyone sees.** With `KickRequest`, the avatar sets it and the app leaves it alone. Avatars without `KickRequest`: the app sends 1 little, 2 strong, 3 big (editable in Settings > Advanced), then back to 0 after 1.5 s, and during labor **4 = a contraction**, held 30 s. |
| `Pregnancy/Labor` | int, synced | App | **Labor.** 0 none, 1 early labor, 2 water broken, 3 pushing, 4 born (while the belly goes down, about 10 s). Use the change to 2 for the water breaking. Eggs ([eggs.md](eggs.md)): 1, 3 (laying), 4 (laid), never 2. |
| `Pregnancy/FetalSounds` | bool, synced | Both | **Heartbeat / womb sounds on or off.** You toggle it in-game; the app keeps it the same on every avatar. |

### Read only: WooHoo detection

| Parameter | Type | Who sets it | What it does |
|---|---|---|---|
| `OGB/Orf/<socket>/...` | float, local | VRChat (SPS) | **How deep another player is in a socket.** The app watches these to notice a WooHoo. Made by VRCFury SPS sockets with haptics on. See [SPS sockets](#2c-sps-sockets-read-only-for-detecting-woohoos). |
| `OGB/Socket/<socket>/...` | float/bool, local | VRChat (SPS3) | The same for avatars built with SPS3 (VRCFury 1.1442 and later): how far another player's plug tip is, and the plug's length. |
| `OGB_ENABLED`, `OGB/Enabled` | bool, local | App | Turns those socket values on (VRCFury keeps them at 0 until an app asks). |
| `OGB/HapticsDisabled` | bool, local | VRChat (SPS3) | There when VRCFury's haptics were off at upload: no socket values, so no WooHoo detection on that avatar. |

---

## 1. Ports and discovery

| What | Value |
|---|---|
| Preferred | **OSCQuery**: the app advertises itself over mDNS, VRChat finds it and sends to it. The app finds VRChat the same way and reads the avatar's parameter list. No ports to set. |
| Fallback send | UDP `127.0.0.1:9000` (VRChat's input) |
| Fallback receive | UDP `9001` (VRChat's output). Only one app can hold this port, which is why OSCQuery is preferred. |
| Also used | `/avatar/change` (VRChat sends the avatar ID on every avatar switch) |

Turn on OSC in VRChat: Action Menu > Options > OSC > **Enabled**.

---

## 2. Parameters

Every parameter uses the **`Pregnancy/`** prefix. VRChat's limit is 256 synced bits. A synced bool costs 1 bit and a local parameter costs nothing.

**Bits (VRChat SDK 3.10.6 and later):** synced ints and floats can use fewer than 8 bits. In the avatar's **VRC Expression Parameters**, tick **Show Advanced Options** on the parameter, then set **Bits** and **Representation**. The **Bits** column below is what we recommend. The Preg Sys SDK (1.0.8 and later) already sets these values. On older SDKs every synced int and float costs 8 bits, the number in brackets. The OSC addresses and value types stay the same. Unsigned floats run from 0 to 1, in steps of 1/(2^bits − 2): 1/126 at 7 bits. Signed 8-bit floats step by 1/127.

### 2a. App parameters

What the app drives or reads. Rename them in **Settings > Advanced** (or per avatar under **Avatars**); set a name to empty to turn one off.

| Name | Type | Synced | Bits | What it does |
|---|---|---|---|---|
| `Pregnancy/Stage` | float | yes | 7, unsigned (8) | **Belly size**, 0 to 1. Written by the app. **Required.** |
| `Pregnancy/BellyExtra` | float | yes | 7, unsigned (8) | Optional. **Extra size**, 0 to 1, for the SDK's Bigger Belly (`Belly_Bigger` × Stage). Bigger for twins and more, then growing slowly after the due date; each can be turned off under Settings > Belly. See [Extra size](#extra-size). |
| `Pregnancy/AppActive` | bool | **no** | 0 | True while the app runs. False on exit. **Required.** |
| `Pregnancy/AppHeartbeat` | bool | **no** | 0 | Flips every second while the app runs. **Required.** |
| `Pregnancy/Control/Start` | bool | **no** | 0 | Optional, name fixed (Start, Pause and Stop are made for this app, so they can't be renamed or given per-avatar names). Read. Button in the avatar's Settings > App Controls menu: starts a pregnancy with the saved length. Held for 2 seconds from week 37: starts labor. |
| `Pregnancy/Control/Pause` | bool | **no** | 0 | Read. Button: pauses, or resumes if paused. |
| `Pregnancy/Control/Stop` | bool | **no** | 0 | Read. Button: held for 2 seconds, stops the pregnancy (removed as if it never happened). |
| `Pregnancy/FertileLevel` | int | yes | 2, values 0–3 (8) | Optional. 0 low, 1 medium, 2 high, 3 peak. 0 while pregnant or waiting. |
| `Pregnancy/Waiting` | bool | yes | 1 | Optional. True during the grace period after a WooHoo. |
| `Pregnancy/BabyCount` | int | yes | 4, values 0–15 (8) | Optional. How many babies, from the start of the pregnancy (before the app reveals it at week 12 too). 0 when not pregnant. |
| `Pregnancy/Labor` | int | yes | 3, values 0–7 (8) | Optional. **Labor phase:** 0 none, 1 early (contractions getting closer), 2 the water broke, 3 pushing, 4 born (held while the belly goes down over about 10 s, then 0). See [Labor and birth](#labor-and-birth). |
| `Pregnancy/KickRequest` | int | **no** | 0 | Optional, not saved. **How hard:** 1 little, 2 strong, 3 big, 4 a contraction, then back to 0 after 1.5 s (a contraction: 30 s). Fixed codes (Kick values don't apply). The avatar picks a kick of that strength and syncs it on `FetalMovement`. When the avatar has it, the app never writes `FetalMovement`. |
| `Pregnancy/FetalMovement` | int | yes | 4, values 0–15 (8). Custom kick values above 15 need 8. | Optional. **The kick everyone sees.** With `KickRequest`, the avatar sets it. Without it (older SDKs, other avatars), the app sets it to the little / strong / big kick code (default 1 / 2 / 3, editable under Settings > Advanced > Kick values), then back to 0 after 1.5 s. The SDK's kick layer plays a different kick for each code, and only rolls its own kicks while `Pregnancy/AppActive` is off. Kicks start at week 16; strong from 24, big from 32. An avatar with either one can kick. |

Older names still work as backups: `Pregnancy/Active`, `Pregnancy/Heartbeat` and the `PregnancyOSC/...` names. Parameter files from earlier versions are upgraded to the new names automatically (names you changed yourself are kept).

**App is running + Heartbeat (optional, only if your avatar has its own counter):**
1. Add `Pregnancy/AppActive` and `Pregnancy/AppHeartbeat` to the expression parameters: bool, **not synced**, **not saved**, default false.
2. In the counter's animator layer, only let it run when `AppActive` is false.
3. Add a small local-only watchdog layer: "Beat A" (`AppHeartbeat` true) and "Beat B" (false), each switching to the other on change. From each, a transition with exit time 5 s goes to "Timeout", which has a local parameter driver setting `AppActive = false`.

If your avatar makes its own random kicks, have its kick layer pause while `AppActive` is on too, so only the app's kicks play.

**Kicks on your own avatar:** the simple way is `FetalMovement` alone (synced int): play a kick for 1, 2 and 3, and a contraction for 4. To pick the kick on the avatar instead, add `KickRequest` too (int, **not synced**, **not saved**): a local-only layer turns each request (1–4, "how hard") into the kick to play and writes it to `FetalMovement` ("the kick everyone sees"), then clears it when the request goes back to 0.

**Without these, everything still works.** The app writes the belly about once a second, which overwrites anything the avatar's counter adds in between.

### 2b. Sync

Parameters that **follow you onto every avatar**. The app remembers the last value it sees in-game and sends it again whenever you switch avatars (after giving the new avatar about 3 seconds to load, again when it has loaded, and again at 10 seconds). Values the new avatar reports (its own saved values) are never remembered: VRChat reports them as it loads, a moment BEFORE it says the avatar changed. From the log's "Switching" line (written when the switch starts) until 1.5 s after the new avatar's parameters show up over OSCQuery, reported values are ignored, however long loading takes (30 s cap if they never show up). Other changes are held for "Wait before remembering a change" (Settings > Advanced > Sync, default 2 s) and dropped if the avatar changes in that time (the backup when log reading is off). A saved Hide Belly that's on is sent every 0.5 s from the "Switching" line (or the avatar change) until 1.5 s after the new avatar loads, so its belly isn't seen while it loads. When it's off but the app sets the belly (a pregnancy that isn't paused, waiting to find out, or a belly left from an ended one), Hide Belly = true is sent the same way, then your saved value (off if never set) right after the belly's size, so it never shows at the avatar's own saved size first. Avatars the app leaves alone aren't hidden. Values can also be set in the app (Settings > Follow you, or **Show** on Home's hidden-belly note): saved and sent right away, replacing any in-game change still waiting. **Safety** (Settings > Safety, from the log's instance type: Public, Friends+, Invite, Group Public, ...; default Public and Group Public) sends Hide Belly = true in those instances without saving it, also every 0.5 s from an avatar change until it has loaded. Hide Belly reported there isn't saved; turning it off in-game shows the belly in this instance (like Home's **Show here**) and turns the saved Hide Belly off. Leaving sends the saved value again (off if never set). Add, rename or remove them in **Settings > Advanced > Follow you (Sync)**.

| Built-in entries | Type |
|---|---|
| `Pregnancy/HideBelly` (role `hideBelly`) | bool |
| `Pregnancy/FetalSounds` (role `fetalSounds`) | bool |
| `Pregnancy/Visibility` (role `visibility`) | int (0 everyone, 1 friends only, 2 only me) |

The built-in entries are always there and keep their type (bool, or int for Visibility): rename them if an avatar uses other names, but they can't be removed (one missing from the file comes back on load). The app finds them by their `role`, not their name, so a renamed Hide Belly keeps its special handling. Older files without roles: the entry with the default name, or one of the right type ending in `HideBelly` / `FetalSounds` / `Visibility`, gets the role.

Anything else can go here (any name, as bool, int or float) **except app parameters**: their names, backup names and per-avatar names are blocked, because the app already controls them. Sync entries don't count toward the app's bits; they're parameters your avatar already has.

### 2c. SPS sockets (read only, for detecting WooHoos)

VRCFury SPS sockets with haptics on expose `OGB/Orf/<socket>/<channel>` floats (the same ones OSC Goes Brrr reads). The app finds them on the avatar you're wearing and asks VRChat to send them.

- VRCFury keeps these at 0 until an OSC app sets `OGB_ENABLED` to true. While detection is on and the avatar has sockets, the app sends `OGB_ENABLED` true whenever it reads it as off (it resets on every avatar load). It never sets it false.

- Watched channel per socket (best available): `PenOthersNewRoot`, then `PenOthers`, then `PenOthersNewTip`. "Others" = another player.
- "Self" channels (your own touches) and plugs (`OGB/Pen/...`) are ignored.

**SPS3** (VRCFury 1.1442 and later; it removes the `OGB/Orf/` names on upload) uses `OGB/Socket/<socket>/...` instead, with no ready-made depth. The app works it out like OSC Goes Brrr 2.1.31:

- `DepthOthers`: 0 to 1, above 0 when another player's plug is in range. `DepthOthers_PointSeparation`: meters from the plug's tip to the socket.
- An SPS3 plug (any `DepthOthers_CollisionTag_SPS/Plug/...` on) gives its length as `DepthOthers_SenderLossyScaleZ`. An older plug's length is guessed on first contact from the socket's `DepthRadius` (read from OSCQuery: it never changes, so VRChat never sends it) and kept while it's all the way in.
- Depth = 1 − separation ÷ length, 0 to 1, then the same depth and time rules as below. Socket names are the same as before, so hole types and picked sockets carry over.
- The app sends `OGB/Enabled` true as well (in SPS3 it only gates touch contacts, which the app doesn't use; OSC Goes Brrr sends it too).
- Built from VRCFury's release candidate (1.1442.1-beta.8) and OSC Goes Brrr 2.1.31; not yet tested on a live SPS3 avatar.

**Newer SPS versions.** VRCFury adds `OGB/Version/<n>` to every haptics avatar (11 for SPS3) and bumps it when sockets or plugs change. The app knows up to 11. An avatar with a higher number gets a warning in Settings > Detecting WooHoos and on its Avatars page ("uses a newer SPS than this app knows"), instead of detection quietly stopping. Avatars without the parameter (older builds) get no warning. The version has moved before (`VFH/Version/9` and `/10` before SPS3), so both names are read, and in case it moves again: an avatar with `OGB/...` parameters the app doesn't know (anything but `Socket`, `Orf`, `Plug`, `Pen`, `Touch`, `Version`, `Enabled`, `HapticsDisabled`) and no sockets it can read gets the same warning.
- **Hole types (global):** each socket gets a type from its name: Vaginal (vagina, pussy, womb…), Anal (anal, ass, butt…), Oral (mouth, throat…) or Other. Settings chooses which types count on every avatar (default: Vaginal only).
- **Per avatar** (its page under Avatars): fix a socket's type if its name is unusual, or pick exactly which sockets count on that avatar (overrides the global types).
- A WooHoo counts when a socket that counts is past the depth you set for the total time you set (default 30% for 20 s). One per session; a session ends after a quiet gap (default 2 min), or when a WooHoo's result is revealed. A socket value that hasn't changed for a whole gap doesn't count (VRChat only sends changes, so a lost 0 can't keep a session open).
- Settings > Detecting WooHoos shows each socket with a live meter.

These are local parameters on the avatar, so they cost no synced bits.

### 2d. Budget

| Set | Synced bits (SDK 3.10.6+) | Older SDKs |
|---|---|---|
| Belly only (minimum) | 7 | 8 |
| Belly + Extra size | 14 | 16 |
| App is running + Heartbeat | 0 (local) | 0 (local) |
| Fertility, babies and kicks (optional) | +11 | +25 |
| Labor (optional) | +3 | +8 |
| **All app parameters** | **28** | **49** |

The Preg Sys SDK 1.0.8's own synced parameters, with every feature on, use 22 bits: Stage 7, BellyExtra 7, HideBelly 1, Visibility 2 (Who Sees It: 0 everyone, 1 friends, 2 only me; the app only keeps it, see Sync), FetalMovement 4 (it uses kicks 1–9), FetalSounds 1.

### 2e. Sent to OGB (Feel it), not to VRChat

With **Settings > Feel it > Toys (OGB)** on, the app sends these straight to OscGoesBrrr's OSC port (found over OSCQuery: OGB advertises itself as `OGB`, and its `?HOST_INFO` has the port). They are **not** avatar parameters: nothing goes on the avatar, nothing is synced, and VRChat never sees them. In OGB, on a toy, click **Link To... > VRC Avatar Parameter** and type the name. Step by step: [feel-it.md](feel-it.md#toys-ogb).

| Name | Range | What it is |
|---|---|---|
| `PregnancyOSC/Kick` | 0 to 1 | A kick (weak 0.35, strong 0.7, big: a double 1.0) |
| `PregnancyOSC/Contraction` | 0 to 1 | A 30 s wave, up and down, for each contraction |
| `PregnancyOSC/Moment` | 0 to 1 | The water breaking (three fading pulses) and the birth (a heartbeat, then a long hug) |
| `PregnancyOSC/All` | 0 to 1 | The highest of the three |

Each buzz is held at least 400 ms (OGB reads on its own clock). OGB forgets every value on an avatar change and only reads values while VRChat is connected, so a value that's on is sent again each second. Settings > Feel it scales them (Strength) and picks which ones play.

---

## 3. How the app drives the belly

| Situation | What the app does |
|---|---|
| Running, pregnant | Writes `stage` from the timeline about every `sendIntervalMs` (default 1 s) when it changed by at least `minStageChange`, and re-sends it every second anyway so in-game changes are put back. Plus Active and the heartbeat. |
| Running, pregnancy paused | Does not write `stage` or `bellyExtra`, so you can set them in-game. Both are sent again on resume. Kicks carry on. |
| Running, not pregnant | Does not write `stage` (so the in-game menu still works). Still holds Active and the heartbeat. |
| App starts or VRChat connects | **Snaps** `stage` to the app's timeline, ignoring whatever the avatar did while the app was closed. A visible jump is expected. |
| Avatar change | Loads that avatar's pregnancy (or its linked group's), snaps the belly, then re-sends the Sync parameters once the avatar has loaded. A birth's belly going down stops at the switch (it was the old avatar's). |
| An avatar whose pregnancy ended while you weren't wearing it | VRChat saves `stage` on each avatar, so it would come back with its old belly. If a pregnancy it showed (its own or its group's) ended or was stopped since you last wore it (stopped ones are remembered in `stops`), `stage` is set to 0 with each full send until it has loaded, then left alone (the menu works again). Avatars that never showed a pregnancy keep their own belly. |
| A WooHoo (SPS sockets) | With Fertility on, the app starts a **grace period** (holds the belly at 0, sets `waiting`) and reveals the outcome later; with Fertility off, a pregnancy starts right away. The wait is real time: 1/20 of the pregnancy length picked last, or a fixed *Find out after* (Settings > Fertility: 10 min to 1 day, at most 1/4 of that length). A new choice applies from the next WooHoo, and shortens a wait already running then (it never lengthens one). The waiting card stays on the first WooHoo in a wait, so it can't give the result away. The avatar's own fertility trigger is not used. |
| Chatbox (Settings > Chatbox, off by default) | Shows a message per event (started, paused, resumed, stopped, born, WooHoo, not pregnant, achievement) with `/chatbox/input`, at most one every 2 s, then clears it after "Show each message for" (default 8 s). Optional status line ("Always show pregnancy status", with or without the partner) is re-sent every 4 s while pregnant, and comes back after each event message. |
| Exit (or VRChat closes, or tracking paused) | Sends the final belly value, then Active false. The avatar's clock carries on from there. |
| Past the due date | `stage` stays at 1. `bellyExtra` grows slowly from where it is up to 1 over `overdue.maxOverdueFraction` of the term (default 15%, about 6 weeks at 9 months), then stops. See [Extra size](#extra-size). |
| Labor | See below. Kicks stop; contractions go out instead (4 on `kickRequest`, or on `fetalMovement` for avatars without it). |
| Birth | The belly (and extra size) goes down to 0 over about 10 s, with `labor` = 4, then the belly is left alone. |

### Extra size

**What it is.** Extra size (`Pregnancy/BellyExtra`, 0 to 1) makes the belly bigger than a normal full-term belly, using the SDK's **Bigger Belly**. 0 is your avatar's normal belly; 1 is its biggest (`Belly_Bigger` at 100%).

It grows along with the belly: on the avatar, `Belly_Bigger` = Extra size × `Stage`. So a twin belly is only a little bigger early on, and fully bigger at full term.

**Where it comes from.** Two settings in **Settings > Belly** add to it. Each one can be turned off.

1. **Bigger for twins and more:** more babies, bigger belly. Set when the pregnancy starts, and it doesn't change.
2. **Keep growing when overdue:** after the due date the belly keeps growing, slowly, up to the biggest size.

#### 1. Bigger for twins and more

**Litters off** (Settings > Babies, or per avatar in Avatars): you can have 1 to 4 babies.

| Babies | 1 | 2 (twins) | 3 (triplets) | 4 (quads) |
|---|---|---|---|---|
| Extra size | 0 | 0.35 | 0.60 | 0.80 |

**Litters on**: you can have 1 to 8. Your usual litter size is your avatar's normal belly; only babies **over** the usual size make it bigger.

| Babies over the usual size | none (or fewer) | 1 | 2 | 3 | 4 | 5 | 6 | 7 |
|---|---|---|---|---|---|---|---|---|
| Extra size | 0 | 0.15 | 0.30 | 0.45 | 0.60 | 0.70 | 0.80 | 0.90 |

For example, with a usual litter of 4: 4 babies is 0, 5 is 0.15, 6 is 0.30, 8 is 0.60.

#### 2. Keep growing when overdue

After the due date, Extra size grows from where it is up to 1. It starts slowly (no jump on the due date), speeds up, then slows down again, and reaches 1 about 6 pregnancy weeks after the due date (`overdue.maxOverdueFraction`, 0.15 of the pregnancy's length):

| After the due date | 0 | 1 week | 2 weeks | 3 weeks | 4 weeks | 6 weeks |
|---|---|---|---|---|---|---|
| Share of the way to 1 | 0% | 7% | 26% | 50% | 74% | 100% |

These are **pregnancy weeks**, the ones Home shows, so they scale with how long your pregnancy lasts (Home > Length). In real time, full Extra size comes:

| Pregnancy length | 2 weeks past due (26%) | Full (6 weeks past due) |
|---|---|---|
| 9 months | 2 weeks | 6 weeks |
| 1 month | 1½ days | 4½ days |
| 1 week | about 8 hours | about 1 day (25 h) |
| 1 day | about 1 hour 12 min | about 3½ hours |

Labor's timing (Induce at week 41 to 43) uses the same weeks, so the two stay in step at any length.

Twins and more already have some Extra size, so they have less left to grow.

#### Together

| Extra size | Due date (week 40) | Week 42 | Week 43 |
|---|---|---|---|
| One baby | 0 | 0.26 | 0.50 |
| Twins | 0.35 | 0.52 | 0.68 |
| Quads | 0.80 | 0.85 | 0.90 |

Most pregnancies have started labor by week 42 or 43 (Settings > Labor and birth), so you'll usually only see the first two columns.

**Too big on your avatar?** The app only says how far to go; your avatar decides how big that is. Turn down `Belly_Bigger` in the Bigger Belly clip (or sculpt a smaller `Belly_Bigger`), and everything above shrinks with it.

(Before 0.21, overdue went from 0 to 1 in about 2 weeks. Saved settings with that old value move to the new one; a value you changed yourself stays.)

### Labor and birth

- **When labor starts** (Settings > Labor and birth): *Surprise* (default, a day from week 37 to 42 picked when the pregnancy starts, most likely about 40; twins a week earlier, triplets 2.5, 4+ 4), *Due date*, or *When I say*. *Induce at* (week 41 to 43, off by default) starts it by then.
- **Only in-game:** labor starts and moves only while VRChat is linked and you wear an avatar that has `Pregnancy/Labor` (or whose parameter list isn't known). When it's due, it starts 1 to 5 minutes later, so never while the avatar loads. On any other avatar it waits (the pregnancy stays at full term), or pauses partway and picks up when you switch back. "Welcome your baby" on Home always skips straight to the birth.
- **Phases** take *Labor length* (default 20 real minutes, whatever the pregnancy length): early labor half of it (a contraction every 5 minutes, closing in to 2), water broken 30% (every minute), pushing 20% (every 45 s). 15% of the time the water breaks first and early labor is skipped.
- **Contractions start** *after the water breaks* (quiet early labor): during early labor `labor` stays 0, kicks carry on and no contractions are sent, so the water breaking (`labor` = 2) is the first sign on the avatar.
- **Resting holds off labor** (off by default): labor only starts, and the water only breaks, while you're up. Up = not `Seated`, not `InStation`, and `Upright` at least 0.7 (VRChat built-ins, read only, free). Once due, labor starts while you're up with a chance each second (about 4 minutes on average, 2 while walking, `VelocityMagnitude` at least 0.6). Resting in early labor keeps the contractions going but stops just before the water breaks. *Induce at* still starts labor while resting. **In VR with SteamVR running** (VRChat's `VRMode` = 1, and **Use SteamVR tracking** on under it, the default), SteamVR's own tracking decides instead of `Upright`, in raw tracking space so playspace movers can't fool it: resting = the headset held 0.45 m or more below your standing height, the headset tipped about 70° or more over (on your back or side), or the waist tracker (SteamVR > Manage Trackers) showing you lying down; changes count after 3 s. Your normal height (shown under it): **Set height now** measures the headset above SteamVR's floor and uses that (stand, or sit up if that's your normal). With **Set height automatically** on (default) it's also learned: the highest the worn, level headset has spent 20 s at in total (no walking needed), saved as height above the floor (it only goes up). Off: only the height you set, and with none set only tilt and the waist tracker count. A saved height means starting a session seated still counts as resting. Glitch guards: only fully tracked readings count (a glitch never stays put 20 s), heights 0.9–2.3 m above the floor only, and no floor if the room setup's floor looks wrong (nothing saved or loaded then). If SteamVR says resting by height for 10 minutes while VRChat's `Upright` says standing (0.9 or more, not seated), Home and Settings suggest **Set height now** or **Forget it** (never done by itself). A warning shows when full-body trackers have no waist role. Debug mode shows all the live values.
- **Eggs** (the avatar's Eggs switch, see [eggs.md](eggs.md)): no water breaking. Early labor 60%, laying 40% (`labor` = 3), then laid (4). The eggs hatch later in the app (no parameter).
- **AFK:** while VRChat's `AFK` is on, labor doesn't start and its clock stops.
- **Safety** (Settings > Safety, needs log reading): in the instance types picked under *Labor waits in* (default Public and Group Public), labor doesn't start (not even induced or from a WooHoo) and labor under way pauses. Starting it by hand works, but it waits too. Allowing labor in Public or Group Public asks first.
- **Other parent** (needs log reading): *Labor waits for the other parent* holds the start until the one you're pregnant by is in the instance (gone less than 2 minutes still counts). Once labor starts it keeps going if they leave. *More active with the other parent here* (Kicks) makes kicks twice as often and stronger, adds a kick soon after they arrive, and makes contractions a little closer. An unknown other parent turns both off.

---

## 4. Decisions so far

| Question | Decision |
|---|---|
| Avatar clock ran while the app was closed | Snap back to the app's timeline. |
| SDK changes | None. The app is self-contained; avatar-side pieces in 2b are optional. |
| Conception in-game | Start a pregnancy automatically. |

## 5. Open questions

1. **Speed on exit:** should the app set `progressionSpeed` on exit so the avatar keeps the app's pace? (It changes a saved menu setting, so it's off for now.)
2. ~~Overdue~~: answered. Labor starts by week 42 on its own (unless *When I say*), and the overdue belly stops growing at full extra size.
