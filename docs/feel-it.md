# Feel it: toys, controllers and shockers

**Settings > Feel it** lets you feel your pregnancy: kicks, contractions, the water breaking and the birth. It can send them to:

- **Toys**, through [OscGoesBrrr (OGB)](https://github.com/OscToys/OscGoesBrrr)
- **Your SteamVR controllers**, as a buzz
- **A PiShock or OpenShock**, as a vibration (and, only if you allow it, a shock for big moments)

Everything starts **off**. You turn on only what you want.

---

## ⚠️ Read this first

> **You use toys and shockers at your own risk. Staying safe is up to you.**
>
> Pregnancy OSC is a fun app, **not a safety device**. It can send late, at the wrong time, or not at all, and it can break. A toy can keep going if OGB or VRChat stops answering.
>
> **Shockers:** follow your shocker's own safety guide ([PiShock](https://pishock.com), [OpenShock](https://wiki.openshock.org/home/safety-rules)). Don't use one if you have a heart condition or a pacemaker. Never put it on your chest, neck or head. Stop if anything hurts.
>
> Set limits on the device's side too (OGB's strength, a PiShock share code's limits, an OpenShock API token's limits). Those hold whatever the app sends. Keep a way to stop everything close by.
>
> This project and its authors aren't responsible for how you use it. Pregnancy OSC isn't made by or connected to OGB, PiShock or OpenShock.

The app asks you to read a warning the first time you turn on toys or a shocker:

<table>
  <tr>
    <td><img src="screenshots/feel-toys-warning.png" alt="The warning before using toys" width="380"></td>
    <td><img src="screenshots/feel-shocker-warning.png" alt="The warning before using a shocker" width="380"></td>
  </tr>
</table>

### What you feel

| Event | Toys (OGB) | Controllers | Shocker |
|---|---|---|---|
| A kick | A short buzz, stronger for stronger kicks (a double for big ones) | A deep thud, then a few uneven squirms at shifting pitch (a double for big ones) | A short vibration (1 s on PiShock's web API) |
| A contraction | A 30-second wave, up and down | A slow deep squeeze that tightens and lets go | A 2 s vibration, or a shock if you allow it |
| The water breaking | Three fading pulses | A pop, a gush, then slowing drips | A 2 s vibration, or a shock if you allow it |
| The birth (or laying) | A heartbeat, then a long hug | Same | A 2 s vibration, or a shock if you allow it |

Turn each one on or off under **What you feel**, at the top of the card. Each shocker also has its own ticks (see [Shockers](#shockers)).

---

## Toys (OGB)

Pregnancy OSC sends its own values straight to OGB. **You don't add anything to your avatar.** VRChat never sees them; only OGB does.

<img src="screenshots/feel-toys.png" alt="Feel it: Toys (OGB) on, OGB found, strength, hold longer and fade out" width="540">

### Set it up, step by step

1. **Install and set up OGB** as usual, with your toys connected through Intiface ([OGB's page](https://github.com/OscToys/OscGoesBrrr)).
2. **In OGB's VRChat settings, keep "Use OSCQuery" on** (it's on by default). That's how Pregnancy OSC finds OGB.
3. **In Pregnancy OSC**, go to **Settings > Feel it** and turn on **Toys (OGB)**. Read the warning and tap **I understand**.
4. Check that it says **✅ OGB found (port …)**. If it says OGB isn't running, start OGB (or restart it).
5. **In OGB**, on the toy you want to use, click **Link To...** and pick **VRC Avatar Parameter**.
6. In its **Parameter name** box, type one of these (capitals matter):

   | Name | What it carries |
   |---|---|
   | `PregnancyOSC/All` | Everything below, together |
   | `PregnancyOSC/Kick` | Kicks |
   | `PregnancyOSC/Contraction` | Contractions |
   | `PregnancyOSC/Moment` | The water breaking and the birth |

   Use `PregnancyOSC/All` for one toy that feels everything. Or link different toys (or the same toy more than once) to different names. You can add OGB's own **Scale** or **Dead zone** to a link too.
7. The names are also under **Set up in OGB** in the card. **Join VRChat** (OGB only listens while VRChat is connected) and press **Test toys** in Pregnancy OSC. Your toy should give a short double buzz.

The **Strength** slider in Pregnancy OSC scales everything sent to OGB (100% sends the full value).

**Hold longer** makes each buzz last up to 3 seconds longer, for toys that need a moment to get going or kicks that feel like a blip. With it on, **Fade out** eases the extra time off instead of stopping at once.

### If it doesn't work

- **"OGB isn't running" but it is:** turn on **Use OSCQuery** in OGB and restart it. With OSCQuery off, OGB listens on a fixed port and the app can't find it.
- **OGB found, but nothing happens:**
  - VRChat has to be running with OSC on (Action Menu > Options > OSC), or OGB ignores everything.
  - Check the name in OGB's link is spelled exactly as above.
- **It stops after switching avatars:** OGB forgets values when you change avatar. The app sends them again every second while something is playing, so the next kick works.

How the values are sent is in [osc-parameters.md](osc-parameters.md#2e-sent-to-ogb-feel-it-not-to-vrchat).

---

## SteamVR controllers

<img src="screenshots/feel-controllers.png" alt="Feel it: SteamVR controllers, the battery note, which hand and strength" width="540">

1. Start SteamVR, then turn on **SteamVR controllers**.
2. Wait for **✅ Ready**, pick **Both**, **Left** or **Right**, and set the **Strength**.
3. Press **Test controllers**.

🔋 This uses more controller battery, mostly in labor: each contraction plays for 30 seconds.

Trackers can't buzz (they have no motor). The app adds a binding called **Pregnancy OSC** for Index, Vive, Quest/Rift, WMR, HP, Cosmos and Pico controllers. If yours don't buzz, check **SteamVR > Settings > Controllers > Manage Controller Bindings** for Pregnancy OSC.

---

## Shockers

Turn on **Shocker (PiShock or OpenShock)**, read the warning, then pick how the app reaches it:

| Connection | What you need | Notes |
|---|---|---|
| **PiShock** (over the internet) | Your PiShock username and API key (pishock.com, Account), and a share code for each shocker (its Share button) | Whole seconds only, so kicks are 1-second buzzes. The share code's own limits apply on top of the app's. |
| **PiShock USB** (hub plugged into this PC) | Your PiShock hub plugged in by USB, with V3 firmware | No internet or account. The hub doesn't say whether a command worked, and share-code limits don't apply: only the app's. On Linux you need to be in the `dialout` group (`uucp` on Arch) to use the port: `sudo usermod -aG dialout $USER`, then log out and back in. |
| **OpenShock** (over the internet) | An OpenShock API token (openshock.app > Settings > API tokens) | Finds your own shockers and ones shared with you. If you run your own OpenShock server, put its API address in the **Server** box. |

### Your shockers

<img src="screenshots/feel-shockers.png" alt="Two shockers on a PiShock hub, each with its own ticks" width="540">

Add as many shockers as you like. For PiShock, type each share code and a name and tap **Add**. For PiShock USB and OpenShock, tap **Find shockers**, then **Add** next to each one.

Each shocker has:

- a **name** you can change
- **On**
- what it feels: **Kicks**, **Contractions**, **Big moments**
- **⚡ May shock**: off for every new shocker. Turning it on asks first. Without it, that shocker only ever vibrates.
- **Test vibrate**, **Test beep**, and **Test shock ⚡** (only on shockers that may shock)

### Shocks, and their limits

<img src="screenshots/feel-shocks.png" alt="Shocks: which big moments, strength, and Arm shocks" width="540">

A shock only happens when **all** of these are true:

1. It's a **big moment** you ticked under **Shocks**: contractions, and/or the water breaking and the birth. **Kicks never shock.**
2. The shocker is set to **⚡ May shock**.
3. You tapped **Arm shocks** (after a second warning). Shocks are **off every time the app starts**, until you arm them again.
4. VRChat's **Safe Mode** isn't on.
5. It's within the limits below. Otherwise it vibrates instead.

| Limit | Value |
|---|---|
| Strongest shock | Your **Shock strength**, and **never over 50**, whatever the settings say |
| Shock length | Always **1 second** |
| Shocks | At most **one a minute** and **10 an hour**, across **all** your shockers together |
| Anything at all | At most one command every **3 seconds** |
| Late commands | Dropped (never sent late), and never retried |

**Test shock** uses the same rules: it needs a shocker that may shock and armed shocks, asks every time, and counts toward the limits. Past a limit it's refused and tells you why.

### Stopping

- **VRChat's Safe Mode** (the panic button) stops everything: toys, controllers and shockers. It also disarms shocks and sends a **stop** over USB and OpenShock.
- **Disarm shocks** also sends a stop over USB and OpenShock.
- Every command has a fixed length, so the device stops by itself even if the app closes or crashes. PiShock's web API has no stop, but its commands are short and end on their own.

### Where your logins go

Your PiShock API key, OpenShock token and shocker list are saved **encrypted on your PC only** (on Linux, in your keyring: KWallet or GNOME Keyring must be running), never in the save, backups, exports or Copy details. See [SECURITY.md](../SECURITY.md#your-keys-and-tokens).
