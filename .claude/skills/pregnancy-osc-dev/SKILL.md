---
name: pregnancy-osc-dev
description: The maintainer's day-to-day loop for the Pregnancy OSC app in this repo, with ready scripts. Use it whenever the user says commit, build, rebuild, install, "build and install", relaunch, launch with no save / --no-save, push, release, "push a release", "commit, push, release, build and install" (any mix of these), "give me the build link", update the GitHub page / README / screenshots / docs, or asks for a reply to paste into a GitHub issue or Discord. Also use it before ending any turn that changed app code here, to check the twins and docs that CLAUDE.md asks to keep in step.
---

# Pregnancy OSC: commit, build, test, release

CLAUDE.md has the project's rules. This skill is the *how*: the order of
steps, the scripts that do them, and what the user expects back. Read
CLAUDE.md's rules as still in force; nothing here loosens them.

Scripts live next to this file in `scripts/`. Run them with the PowerShell
tool (they set up PATH for cargo and node themselves):

```
powershell -ExecutionPolicy Bypass -File ".claude\skills\pregnancy-osc-dev\scripts\<name>.ps1" <args>
```

The user speaks in short verbs. Map them like this, and do every step they
named, in this order, without asking again:

| They say | Do |
|---|---|
| commit | Preflight, then commit (below). |
| build / rebuild / build and install | Always local: `build-install.ps1` builds the local installer and installs it silently. Never a GitHub release. Don't launch the app. |
| give me the build link | The installer path that `build-install.ps1` printed, as a clickable path. |
| launch / relaunch with no save, test it | `no-save.ps1` (builds the release exe if needed, stops old test copies, starts `--no-save`). |
| commit | A local commit only. |
| push | Ship it: a release through Release (below), as a beta or a normal release. Ask "beta or release?" in one line if it isn't clear. A plain `git push origin main` only when the user says those words or "push to main". |
| release / push a release | Release (below). |
| commit, push, release, build and install | Commit → release (it pushes) → build and install, so the local install carries the new version. |

"Skip launch" and "no need to run a --no-save copy" mean: build and install
only. A request to stop means stop now, mid-step.

## Preflight (before every commit and release)

```
powershell -ExecutionPolicy Bypass -File ".claude\skills\pregnancy-osc-dev\scripts\preflight.ps1"
```

It runs `cargo test --workspace`, `npm test`, `svelte-check`, checks every
command in `generate_handler!` has its twin in `src/lib/mock.ts`, and scans
the pending changes for the user's Windows user name, git email and home
path (the repo is public). Use `-Quick` to skip the slow tests when only
docs changed. Fix what it reports; don't commit around a failure. If a test
fails for a reason unrelated to the change, say so plainly with the output.

Then look over the change yourself for what a script can't judge, the "keep
in step" pairs from CLAUDE.md:

- User-facing change → README feature list / "How it behaves" table and the
  matching `docs/*.md` in the **same commit**. Troubleshooting changes go in
  both `docs/troubleshooting.md` and `TroubleshootCard.svelte`.
- New thing the app talks to or keeps secret → `SECURITY.md`.
- Achievements → ids/titles match in `achievements.rs` and `achievements.ts`.
- Parameters → `docs/osc-parameters.md` and the mapping version.
- `VOTES` in both `Settings.svelte` and `updates.rs`.
- A new debug tool that fakes data marks it `debug`.
- Names and faces go through the privacy helpers.

## Commit

Stage everything that belongs to the change and commit in the repo's style:
a short plain title (`Area: what changed for the player`, e.g. `Movement
chart: run the line edge to edge`), a blank line, then `- ` bullets wrapped
at ~72 columns when there's more than one thing, then the attribution line
from the system reminder. Use a heredoc (`git commit -q -F - <<'MSG'`) in
Bash. If the work closes or touches a GitHub issue, put `#N` in the title or
body so it links; the user sometimes wants the issue left open, so never
write "Fixes #N" unless they say close it.

Commit locally only; pushing is a separate verb.

## Build and install

```
powershell -ExecutionPolicy Bypass -File ".claude\skills\pregnancy-osc-dev\scripts\build-install.ps1"
```

Takes a few minutes: run it in the background and carry on, or wait if
nothing else is left. It runs `npx tauri build --config
src-tauri/tauri.local.json`, then the NSIS installer with `/S` (per-user;
the installer closes the running installed app itself). Add `-NoInstall` if
the user only wants the file (to send to a tester). Report: built version,
installed or not, and the installer path. Never launch the installed app
unless asked.

## Test on real data without saving

```
powershell -ExecutionPolicy Bypass -File ".claude\skills\pregnancy-osc-dev\scripts\no-save.ps1"
```

Builds `target/release/pregsys-companion.exe` with the custom protocol if
it's older than the source, stops earlier test copies from `target/`, and
starts it with `--no-save` (add `-Tray` for `--tray`, `-Debug` to keep a
CDP port open on 9222 for calling commands). If the installed app is
running, the test copy would just hand over to it (single instance), so the
script stops and tells you; ask the user before passing `-StopInstalled`.
Trace and pictures for this run go to `%TEMP%\pregnancy-osc-no-save`.

When a VRChat behavior is in doubt, test it live this way before building a
speculative fix (the user prefers that to adding "unnecessary stuff").

## Release

Only when the user says release. The user's own terminal is the only shell
signed in to push (`run_in_terminal`), and it takes one plain line, so:

1. `release.ps1` refuses to run if `git status --porcelain` shows anything,
   untracked files included, and it stages with `git add -A`, so anything
   left over would land in the public repo. Commit what belongs to the
   work first; for anything else (scratch files, something that shouldn't
   be public), ask the user before excluding or deleting it. Then preflight
   must pass.
2. Pick the version. Latest tag: `git describe --tags --abbrev=0`. A new
   setting, screen, button or behavior players can use → minor (0.19.1 →
   0.20.0). Fixes, wording, docs, polish, or a small change to something
   that already exists → patch (→ 0.19.2). When in doubt, patch. Say which
   you picked and why in one line; the user can overrule.
3. Write the notes from `git log <last tag>..HEAD --format='%s%n%b'` to a
   file in your scratchpad, `release-notes-<version>.txt`, UTF-8:

   ```
   <Title: the headline, in plain words>

   - <one bullet per thing a player would notice, plain words>
   - <a feature with a doc page ends with its full URL, e.g.
     Setup: https://github.com/CukroTheOtter/pregnancy-osc/blob/main/docs/feel-it.md>
   - Fix: <what was wrong, now right>
   ```

   Players read these in the What's new pop-up: say what they'll see, not
   how it was built; no file names, no internal names (`Driver`,
   `PiLimiter`). "WooHoo" for in-game fun. If the user said the last
   release's pop-up didn't show, fold that release's notes in too and say
   so in the title, like v0.19.1 did ("(0.19.0 and 0.19.1)").
4. Run, with `run_in_terminal` and `cwd` set to the repo's absolute path:

   ```
   powershell -ExecutionPolicy Bypass -File ".claude\skills\pregnancy-osc-dev\scripts\run-release.ps1" -Version X.Y.Z -NotesFile "<absolute path to the notes file>"
   ```

   It checks the notes (title, blank line, bullets), then calls
   `scripts\release.ps1` (bump, tests, commit, annotated tag, push). Read the
   terminal afterwards (`read_terminal`) and report what happened: the tag,
   and that GitHub Actions builds, signs and publishes it in ~10–15 min,
   with the link `https://github.com/CukroTheOtter/pregnancy-osc/actions`.
   If it failed, quote the error.

### Beta

When the user says "release as a beta" (or "beta"), see `docs/betas.md`:

- Leave `-Version` out and add `-Beta`. The script picks the next number:
  `0.20.0-beta.1` after `0.19.x`, then `-beta.2`, ... Use `-Beta -Version
  0.21.0` to start a beta for a different version. Dry run: add `-CheckOnly`.
- The title line must say "Beta" (the script checks), e.g.
  `Beta 0.20.0: a smoother bigger belly`. The bullets are as usual, plus one
  that asks for feedback.
- GitHub publishes it as a pre-release. Only people with **Try the next
  beta** on get it, and they see a 🧪 Beta pill in the header.
- Only one beta stays on GitHub: once the build succeeds, the workflow
  deletes the older betas' releases (their tags stay). The final release
  deletes all of its betas. Nothing to do by hand.
- To end a beta, release the plain version (`-Version 0.20.0`, no `-Beta`).
  Everyone gets it, and the app turns betas off for the testers. Those
  notes cover the whole version, betas included: most people never saw the
  betas.
- A version that only changes the beta channel itself goes out as a normal
  release first, so people have the switch before the first beta.

Never touch the signing key or its password. Docs-only changes don't need a
release: `git push origin main` in the terminal is enough.

## Update the GitHub page and screenshots

Screenshots come only from the browser preview with demo data, never the
user's real app.

1. `preview_start` with `app-preview` (port 1420). The mock seeds demo data
   (people like "You", avatars like "Bunny Base"); set up whatever state the
   shot needs through the UI or `localStorage`.
2. Set the window to the app's size, open the tab, take the screenshot,
   then crop it with Python/PIL from the saved screenshot file into
   `docs/screenshots/<name>.png` (`optimize=True`). Hide toasts first.
3. Reference it from the README or doc page with alt text.
4. Afterwards: remove `pregsys-mock-data`, `pregsys-open-sections` and
   `pregsys-calendar-hidden` from localStorage, and `preview_stop`.

A feature that needs setup or carries risk gets its own `docs/<name>.md`:
what it does, a disclaimer if it can hurt or embarrass someone, then setup
step by step, then how to turn it off. Link it from the README and from the
next release notes.

## Replies for GitHub issues and Discord

The user often asks for "a msg to copy and paste". They want it to sound
like them, not like an AI:

- Short: under about 60 words for Discord, one or two small paragraphs. A
  GitHub issue reply can run a bit longer when it needs steps. Cover the
  likely cause and the fix; skip side notes (if they come back, answer
  then). They asked a quick question in a chat, not for a guide.
- Casual. Lowercase is fine for Discord. No headings, no bold, no bullet
  lists unless they're steps, no "Great question!", no em dashes, no
  summary at the end.
- Say what changed and what the person should do, in their terms (avatar,
  menu, setting names as the app shows them).
- Don't repeat what's already been said in the thread.
- Give it in one fenced block so it copies cleanly. Never post or send it
  yourself unless the user asks.

## Before you end the turn

Say what's now true in plain words: committed (title), built and installed
(version), pushed, or released (tag). Say what isn't done. If there's a
natural next verb (build, release), offer it as the one question.
