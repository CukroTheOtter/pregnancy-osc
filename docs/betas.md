# Betas

A beta is the next update, out early while it's still being tested. It can have bugs, so it's opt-in, and only for one beta at a time.

## Try a beta

1. Open **Settings > Updates**.
2. Turn on **Try the next beta 🧪**. The app looks for one right away.
3. If there's a beta, it shows as **Beta 0.20.0-beta.1 is ready!** Click **Update now**.
4. While you're on a beta, the header shows a **🧪 Beta** badge.

If there's no beta right now, you get "No beta right now" and the switch turns off again.

## When the beta comes out for everyone

Once that version comes out as a normal update, the app turns **Try the next beta** off by itself and moves you to the normal update. You're back on normal updates, with no betas, until you turn it on again for the next one.

## Going back

Turned it off while on a beta? You stay on that beta until the next normal update is out, then you get that one. The app can't go back to an older version by itself: for that, download the installer of a normal release from the [releases](https://github.com/CukroTheOtter/pregnancy-osc/releases) and run it. Your data stays. (Only the newest beta is kept on GitHub: older betas are removed when a newer one, or the final release, comes out.)

**Disclaimer:** betas can have bugs. Your data stays in the same place as always, but a beta may save things an older version doesn't know about yet. Problems or ideas: Settings > Help the app, or open an issue on GitHub.

## For the maintainer

- A beta is a tag like `v0.20.0-beta.1`. The release workflow publishes any tag with a `-` as a GitHub **pre-release**.
- Only one beta is on GitHub at a time. Once a release is out, the workflow's **Remove old betas** job (`scripts/old-betas.py`) deletes the GitHub releases of older betas: a new beta replaces the last one, and the final release replaces all of its betas. A beta of a newer version stays (for example a 0.20.1 fix released while 0.21.0's beta is open). The git tags stay, so beta numbers are never reused. Nothing is deleted if the build fails.
- The normal update reads `releases/latest/download/latest.json`, which skips pre-releases, so nobody gets a beta without opting in.
- With betas on, the app lists the releases on GitHub's API and picks the newest pre-release, but only if it's newer than the newest release. It then updates from that release's own signed `latest.json`. If there isn't one, the switch turns off (`betaOver`).
- Release a beta with the release helper: `run-release.ps1 -Beta -NotesFile ...` picks the next number (`0.20.0-beta.1` after `0.19.x`, then `-beta.2`, ...). The title line has to say "Beta". The final version (`-Version 0.20.0`, no `-Beta`) ends that beta for everyone on it.
