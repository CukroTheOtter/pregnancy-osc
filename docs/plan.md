# Pregnancy OSC: the plan

Agreed layout and features. Built in the order at the bottom.

## Tabs
**Home · Partners · Avatars · Settings**. The header shows the avatar you're wearing and the link status. Tapping the avatar name lets you view another avatar.

## Home (one avatar, or a linked group)
| State | Shows |
|---|---|
| Not pregnant | **Cycle card**: ring "Day 12 of 28" with the real time left in the cycle (the fertile window shaded deeper towards the peak; with set hours, a 24-hour clock instead), chance now (Low / Medium / High / Peak), "next fertile window in …". Length card. Small "start manually". |
| Waiting | "💕 You WooHoo'd with **Ember** at Cozy Cabin." Countdown "You'll find out in 1 day 4 h" (real time, with the date and time). No hint of the outcome. Belly held flat. |
| Any state | **💕 WooHoo history** (folds away, only with a result on this avatar or its group): one row per wait, since a wait has one result. Its first WooHoo's time and world, the partner ("Partner unknown" if nobody was picked), how many WooHoos, and ⏳ Waiting / 🤰 Pregnant / 🤍 Not this time. WooHoos from before results were saved aren't listed (the totals still count them). |
| Reveal (once) | "You're pregnant! 💕" + **estimated due date**, or "Not this time 🤍". OK button. |
| Pregnant | Progress ring (week of 40, plus the real time left: weeks are scaled to the pregnancy length, hours and days are always real), **babies: "Too early to tell" → "It's twins! 👶👶"** (from about week 12), due date, Length, Partner (with "3rd time together · 2 kids"). At the due date: **"Welcome your baby 🍼"**. Small "End early". Shared avatars listed. |

## Me
Stats and achievements (1 Common to 5 Legendary; surprises show a vague hint until unlocked). **📤 Share** draws a picture on your PC, in your app theme: your name and picture, counts, your 3 rarest as rows, and the rest as small icons. Copy or download it. Achievements unlocked while debug mode is on get a 🛠 and stay out of the count and the picture (Debug can clear them). Name, picture and WooHoo count can be left off; partners, worlds and avatars are never on it.

## Partners (new tab)
Everyone you've been with, with fun stats: WooHoos, times pregnant by them, kids together, first/last time. Profile picture if turned on.

## Avatars
- Switch: **same pregnancy on every avatar** / **each avatar has its own**.
- Search box on top. **Groups** (per-avatar mode): one card per group, its avatars share one pregnancy; add avatars with a search picker. Then avatars on their own, then folds for **Older** (not worn in 2 weeks) and **Without the Pregnancy System** (no `Pregnancy/` parameters). Worn or set-up avatars never fold away. Status like "Week 12 · with Rex", "Waiting…", "Not pregnant".
- Avatar page: rename, **group** (or make a new one), which parameters it has (✓/✗), **custom parameter names** (optional, only if this avatar differs), forget.

## Settings
- **VRChat**: control the belly; start on in-game conception.
- **Detecting WooHoos**: **from SPS sockets** (pick sockets, how deep, how long). The avatar's own fertility trigger isn't used.
- **Kicks**: how often, a personality per pregnancy (😴 Sleepy / 🌙 Calm / 🐛 Wiggly / ⚡ Bouncy, from the pregnancy's ID unless picked on the Movement card; `movement::mood_for`, `kickMood.ts`) with busy or quiet 40-minute spells, more with the other parent here, and a WooHoo while pregnant wakes the baby for 15 min (kick in seconds, 3× as often). Giving (your own SPS plug, `OGB/Pen/` and `OGB/Plug/`, read like OGB's `getAdvancedDepth`) wakes it the same way, under the same setting, even with sockets off; it isn't a WooHoo. **Use SPS plugs** (Detecting WooHoos, off by default) makes your plug inside someone a full WooHoo (it can get you pregnant, or start labor late on), which wakes the baby as any WooHoo does. Plug types (`sps::PlugType`, guessed from the name like hole types: 🍆 Body, also any name it doesn't know; 🧸 Toy: dildo, strap, vibe, lollipop…; 🐾 Other: tail, tongue, finger…) decide which plugs count for both, Body only by default, fixable per avatar under Avatars. Names seen on real avatars: "Zcanine Cock", "Dildo", "Actual Wsome Lollipop", "Penis Body", "Body".
- **Fertility**: on/off, a cycle or set hours every day (e.g. 20:00–23:00, local time, can cross midnight; mapped onto the cycle's fertile days so the chance rises and falls inside it), chance at peak, **how many babies** (Realistic / Playful / Lots / Litter: usually 1–8, varies a little / some / a lot; also per avatar), start a new cycle today.
- **Avatar parameters** (shared names): each with name, on/off and a one-line explanation.
- **Safety**: hide the belly / hold labor in picked instance types (default Public, Group Public), never changing your own Hide Belly.
- **Look**: a palette, or Custom: an accent and (optionally) a background, picked on a color wheel (ring for the color, square for paler or vivid, brighter or darker). The rest of the theme is worked out from them (`src/lib/theme.ts`), and your own background decides light or dark by itself.
- Partner guess (logs, pictures), Starting up, Backup.

## Avatar parameters
Everything uses the `Pregnancy/` prefix (old names still work as backups). Full list: [osc-parameters.md](osc-parameters.md).

- **App parameters** (the app drives or reads them): `Pregnancy/Stage`, `Pregnancy/BellyExtra`, `Pregnancy/AppActive`, `Pregnancy/AppHeartbeat`, `Pregnancy/FertileLevel`, `Pregnancy/Waiting`, `Pregnancy/BabyCount`, `Pregnancy/FetalMovement` (kicks 1-3, contraction 4), `Pregnancy/Labor`.
- **Sync** (follow you onto every avatar, anyone can add): starts with `Pregnancy/HideBelly`, `Pregnancy/FetalSounds`, `Pregnancy/Visibility` (Who Sees It). App parameters can't be added here.
- SPS socket params (read): for detecting WooHoos (names found on the avatar).

## Decisions
- Cycle = 1/10 of the pregnancy length; grace = 1/20; peak chance 60% (setting).
- A pregnancy counts from the moment of the WooHoo.
- Baby genders (Random or Off) are rolled at conception and shown from week 20.
- Waiting card shows who you were with.
- Baby count rolled at conception, revealed in the app about week 12 (the avatar's `BabyCount` has it from the start); odds set by the user.
- Kids count when you press "Welcome your baby".

## Build order
1. Avatars + linking (+ per-avatar parameter names).
2. Home states: cycle, waiting, reveal, baby count, due date, birth.
3. Partners tab + stats.
4. Settings: parameters section, fertility, multiples.
5. SPS socket detection (needs testing on a real avatar).

## Ideas (not built)
- **Anonymous partners**: a setting (apart from privacy mode, which is only on screen) so other people's names, user IDs and pictures are never saved. Each person is kept as a code made from their user ID with a secret key on this PC, shown as a made-up name ("Sleepy Otter", always the same). Partners, "Only my partners", the partner guess, stats and achievements keep working. A "Make everyone anonymous" button converts what's saved (can't be undone; offer a backup first). Open questions: keep the key out of backups (safer, but a restored backup sees everyone as new)? Picking "who was it?" after leaving: keep real names in memory only while the app runs, ask right after a WooHoo with several people there, hints after a restart ("left together"), and recognise them when they're in the instance again.
