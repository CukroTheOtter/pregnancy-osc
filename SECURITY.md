# Security

## Supported versions

Only the latest release gets fixes (and the current [beta](docs/betas.md), if there is one). The app updates itself (Settings > Updates), so please update before reporting.

## Reporting a problem

Please don't open a public issue for security problems.

Report it privately instead: go to the [Security tab](https://github.com/CukroTheOtter/pregnancy-osc/security) and click **Report a vulnerability**.

Include what you found, how to reproduce it, and which version you're on. I'll reply as soon as I can and let you know when it's fixed.

## What the app touches

So you know what's in scope:

- **OSC and OSCQuery** with VRChat, on your own computer only (127.0.0.1).
- **VRChat's log and OSC folders**, read-only.
- **SteamVR's config**, only if "Start with SteamVR" is on, to add or remove the app from SteamVR's startup list.
- **SteamVR's tracking** (headset and waist tracker), read-only, only for "Resting holds off labor" with "Use SteamVR tracking" on. **SteamVR notifications**, only if that's on (as the fallback under Settings > Notifications > In VR).
- **XSOverlay and OVR Toolkit** notification APIs (XSOverlay's WebSocket on port 42070, or its older UDP port 42069), on your own computer only (127.0.0.1), only if those are on under Settings > Notifications > In VR.
- **vrchat.com**, only if "Show VRChat profile pictures" is on, to load public profile and avatar pictures.
- **GitHub releases**, to check for updates. Updates are signed and the app refuses unsigned ones. With **Try the next beta** on, it also lists the releases on GitHub's API to find the newest beta (a pre-release), signed the same way.
- **GitHub's API**, to read the release notes for the What's new pop-up.
- **OscGoesBrrr (OGB)**, on your own computer only (127.0.0.1), only if Settings > Feel it > Toys (OGB) is on. The app finds it over OSCQuery and sends it `PregnancyOSC/*` values.
- **A PiShock or OpenShock**, only if Settings > Feel it > Shocker is on:
  - **PiShock over the internet:** `do.pishock.com`, with your username, API key and share codes.
  - **PiShock USB:** your PiShock hub's serial port on this computer. Nothing leaves your PC.
  - **OpenShock:** `api.openshock.app`, or the server address you type in, with your API token.

## Your keys and tokens

Feel it can keep a PiShock API key and share codes, or an OpenShock API token. Here's how they're handled:

- **Encrypted at rest.**
  - **Windows:** they're saved in `shocker.dat` in the app's data folder, encrypted with Windows' DPAPI. Only your Windows account on this PC can decrypt that file; copied to another PC or user, it's useless.
  - **Linux:** they're kept in your desktop's keyring (KWallet or GNOME Keyring, over the Secret Service API), as "Pregnancy OSC shocker details". `shocker.dat` only holds a marker saying so.
  - With no keyring running (or anywhere else), the app refuses to save them rather than write plain text.
- **Kept apart.** They're never in the main save, the daily backups, **Backup > Export**, **Copy details** or the debug log.
- **Never shown back.** Once saved, the app only shows "saved" for a key or token, and only the last 3 characters of a share code.
- **Sent only where they belong:** your PiShock key and share codes only to `do.pishock.com`, your OpenShock token only to the OpenShock server you use. The app never sends them anywhere else.
- **http:// servers.** A self-hosted OpenShock server on `http://` gets your token without encryption; the app warns you. Use `https://`, or `http://` only on your own network.
- **Older builds.** A test build before 0.19.0 kept these in a plain `pishock.json`. On its next start the app moves them into the encrypted file and deletes the plain one.

To remove them all, close the app and delete `shocker.dat` from its data folder (`%APPDATA%\com.pregsys.companion` on Windows, `~/.config/com.pregsys.companion` on Linux). On Linux, also delete "Pregnancy OSC shocker details" from your keyring (KWalletManager on KDE, Seahorse on GNOME). Removing a shocker in Settings > Feel it removes its share code or id. It's also worth revoking the API key or token on PiShock's or OpenShock's site if you stop using them.

For your safety, the shocker also has limits the app can't go past (strength, length, how often). See [docs/feel-it.md](docs/feel-it.md#shocks-and-their-limits). Report anything that gets past them as a security problem, as above.

## How releases are built

Releases are built, signed and published by GitHub Actions from a version tag (`.github/workflows/release.yml`). The app only installs updates signed with the project's key, which lives in the repo's secrets and nowhere in the code. The actions those workflows use are pinned to exact commits, so a changed action can't slip into a build. Dependabot proposes dependency and action updates every week, and they're checked before they go in.
