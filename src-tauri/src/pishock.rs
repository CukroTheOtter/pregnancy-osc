//! The shocker (Settings > Feel it): PiShock over its web API, a PiShock hub
//! plugged in by USB (its Serial API, no internet), or OpenShock's API.
//!
//! The details (PiShock username and API key, OpenShock's token and server,
//! and the list of shockers with what each one does) live in `shocker.dat` next to the save,
//! encrypted with Windows' DPAPI (only your Windows account on this PC can
//! read it); on Linux they're in the desktop's keyring and `shocker.dat` only
//! says so. Never in the save itself, so backups, exports and Copy details
//! never have them. An older plain `pishock.json` is moved into it and
//! deleted. The UI only ever gets keys back as "saved".
//!
//! Safety: every command is one operation with a fixed length (the device
//! stops by itself, so the app closing or crashing can't leave it on). One at
//! a time on one thread, never retried, and dropped if it would be late
//! (`PI_STALE_MS`). Limits are in `pregsys_core::haptics`; shocks need arming
//! each run (`armed`, never saved) and VRChat's Safe Mode disarms them and
//! sends a stop (USB and OpenShock; PiShock's web API has none).

use pregsys_core::haptics::{Feel, PiCmd, PiOp, ShockerLink, PI_STALE_MS};
use pregsys_core::now_ms;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{channel, Sender};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Shown in PiShock's and OpenShock's logs as who sent it.
const NAME: &str = "PregnancyOSC";
const PISHOCK_URL: &str = "https://do.pishock.com/api/apioperate/";
/// OpenShock's own server (`Account::openshock_server` empty).
const OPENSHOCK_API: &str = "https://api.openshock.app";
/// The encrypted details.
const FILE: &str = "shocker.dat";
/// Where an earlier version kept them in plain text (moved into `FILE`, then deleted).
const OLD_FILE: &str = "pishock.json";
/// PiShock hubs on USB (VID, PIDs from PiShock's Serial API docs: Next, Lite).
const USB_VID: u16 = 0x1A86;
const USB_PIDS: [u16; 2] = [0x7523, 0x55D4];
const USB_BAUD: u32 = 115_200;

/// What one shocker does. New shockers never shock until you allow it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ShockerRole {
    pub on: bool,
    pub kicks: bool,
    pub contractions: bool,
    /// The water breaking and the birth.
    pub moments: bool,
    /// May shock (for the big moments ticked above the list, once armed).
    /// Off: it vibrates instead.
    pub shocks: bool,
}

impl Default for ShockerRole {
    fn default() -> Self {
        Self { on: true, kicks: true, contractions: true, moments: true, shocks: false }
    }
}

impl ShockerRole {
    pub fn wants(&self, f: Feel) -> bool {
        self.on
            && match f {
                Feel::Kick(_) => self.kicks,
                Feel::Contraction => self.contractions,
                Feel::WaterBroke | Feel::Birth => self.moments,
            }
    }
}

/// One shocker: a PiShock share code (web), its id on the hub (USB), or its
/// OpenShock id.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Shocker {
    /// Stable, made by the app (the UI refers to shockers by it).
    pub key: String,
    pub link: ShockerLink,
    pub target: String,
    pub name: String,
    pub role: ShockerRole,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Account {
    pub username: String,
    pub apikey: String,
    pub openshock_token: String,
    /// OpenShock: a self-hosted server's API address (empty: openshock.app).
    pub openshock_server: String,
    pub shockers: Vec<Shocker>,
    // One shocker each, from before the list (moved into `shockers` on load).
    #[serde(skip_serializing)]
    code: String,
    #[serde(skip_serializing)]
    usb_shocker: Option<u32>,
    #[serde(skip_serializing)]
    openshock_shocker: String,
}

fn new_key() -> String {
    use std::sync::atomic::{AtomicU32, Ordering};
    static N: AtomicU32 = AtomicU32::new(0);
    format!("s{:x}{:x}", now_ms(), N.fetch_add(1, Ordering::SeqCst))
}

impl Account {
    /// The OpenShock API to use, without a trailing slash.
    fn openshock_api(&self) -> String {
        let s = self.openshock_server.trim().trim_end_matches('/');
        if s.is_empty() { OPENSHOCK_API.to_string() } else { s.to_string() }
    }

    /// Moves the one shocker of older versions into the list.
    fn migrate(&mut self) {
        let mut add = |link, target: String, name: &str| {
            if !target.trim().is_empty() && !self.shockers.iter().any(|s| s.link == link && s.target == target) {
                self.shockers.push(Shocker { key: new_key(), link, target, name: name.into(), role: ShockerRole::default() });
            }
        };
        add(ShockerLink::PiShockWeb, std::mem::take(&mut self.code), "PiShock");
        add(ShockerLink::PiShockUsb, self.usb_shocker.take().map(|i| i.to_string()).unwrap_or_default(), "PiShock (USB)");
        add(ShockerLink::OpenShock, std::mem::take(&mut self.openshock_shocker), "OpenShock");
    }

    /// The login the link needs (PiShock's username and key; OpenShock's token).
    fn login_ready(&self, link: ShockerLink) -> bool {
        let filled = |s: &str| !s.trim().is_empty();
        match link {
            ShockerLink::PiShockWeb => filled(&self.username) && filled(&self.apikey),
            ShockerLink::PiShockUsb => true,
            ShockerLink::OpenShock => filled(&self.openshock_token),
        }
    }

    fn ready(&self, link: ShockerLink) -> bool {
        self.login_ready(link) && self.shockers.iter().any(|s| s.link == link && s.role.on)
    }
}

/// One shocker as the UI sees it (a share code only partly).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShockerView {
    pub key: String,
    pub link: ShockerLink,
    pub name: String,
    /// Which one it is: a hub id, an OpenShock id, or the end of a share code.
    pub label: String,
    /// The hub or OpenShock id (never a share code).
    pub id: Option<String>,
    pub role: ShockerRole,
}

/// What the UI sees (never a key or token).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountView {
    pub username: String,
    pub has_key: bool,
    pub has_token: bool,
    pub openshock_server: String,
    pub shockers: Vec<ShockerView>,
}

/// A change from the UI: only the fields that are set change.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AccountUpdate {
    pub username: Option<String>,
    pub apikey: Option<String>,
    pub openshock_token: Option<String>,
    pub openshock_server: Option<String>,
}

/// A server address the app will use: http(s) only, no spaces. Empty is OpenShock's own.
pub fn check_server(s: &str) -> Result<String, String> {
    let s = s.trim().trim_end_matches('/');
    if s.is_empty() {
        return Ok(String::new());
    }
    let rest = s.strip_prefix("https://").or_else(|| s.strip_prefix("http://")).ok_or("The server address starts with https:// (or http://).")?;
    if rest.is_empty() || rest.contains(char::is_whitespace) {
        return Err("That doesn't look like a server address.".into());
    }
    Ok(s.to_string())
}

fn label(s: &Shocker) -> String {
    match s.link {
        ShockerLink::PiShockWeb => {
            let tail: String = s.target.chars().rev().take(3).collect::<Vec<_>>().into_iter().rev().collect();
            format!("share code …{tail}")
        }
        ShockerLink::PiShockUsb => format!("hub id {}", s.target),
        ShockerLink::OpenShock => format!("id {}…", s.target.chars().take(8).collect::<String>()),
    }
}

/// A shocker found on the hub (USB) or the OpenShock account.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FoundShocker {
    pub id: String,
    pub name: String,
    pub paused: bool,
}

/// Commands for some shockers, all on one link.
type Plan = Vec<(Shocker, PiCmd)>;

enum Job {
    /// From the engine: (commands, link, when they were made).
    Send(Plan, ShockerLink, i64),
    /// The test buttons: send now and answer.
    Now(Plan, ShockerLink, Sender<Result<String, String>>),
    Find(ShockerLink, Sender<Result<Vec<FoundShocker>, String>>),
}

pub struct PiShock {
    account: Mutex<Account>,
    /// None: --no-save (kept in memory only).
    path: Option<PathBuf>,
    tx: Mutex<Sender<Job>>,
    /// Shocks are armed for this run (Settings > Feel it). Never saved.
    pub armed: AtomicBool,
    /// The last thing the shocker's service said (or why it couldn't be reached).
    pub last: Mutex<Option<String>>,
}

impl PiShock {
    pub fn new(dir: PathBuf, read_only: bool) -> std::sync::Arc<Self> {
        let path = dir.join(FILE);
        let old = dir.join(OLD_FILE);
        let plain_old = std::fs::read_to_string(&old).ok().and_then(|t| serde_json::from_str::<Account>(&t).ok());
        let mut account: Account = std::fs::read(&path)
            .ok()
            .and_then(|b| crypt::unprotect(&b).map_err(|e| log::warn!("Shocker: couldn't read the saved details: {e}")).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .or_else(|| plain_old.clone())
            .unwrap_or_default();
        let before = account.shockers.len();
        account.migrate();
        let migrated = account.shockers.len() != before;
        let (tx, rx) = channel::<Job>();
        let me = std::sync::Arc::new(Self {
            account: Mutex::new(account),
            path: (!read_only).then_some(path),
            tx: Mutex::new(tx),
            armed: AtomicBool::new(false),
            last: Mutex::new(None),
        });
        // An older plain-text file (or one shocker from before the list): save it encrypted.
        if (plain_old.is_some() || migrated) && !read_only && me.write().is_ok() && plain_old.is_some() {
            let _ = std::fs::remove_file(&old);
            log::info!("Shocker: moved the details into the encrypted file");
        }
        let weak = std::sync::Arc::downgrade(&me);
        let _ = std::thread::Builder::new().name("shocker".into()).spawn(move || {
            let mut usb = Usb::default();
            while let Ok(job) = rx.recv() {
                let Some(me) = weak.upgrade() else { return };
                let account = me.account.lock().unwrap().clone();
                match job {
                    Job::Send(plan, link, at) => {
                        // Late (the last one was slow): skip it, never fire out of time.
                        // A stop is never late.
                        let stop = plan.iter().all(|(_, c)| c.op == PiOp::Stop);
                        if !stop && now_ms() - at > PI_STALE_MS {
                            log::info!("Shocker: skipped a late command");
                            continue;
                        }
                        let result = operate(&account, link, &plan, &mut usb);
                        if let Err(e) = &result {
                            log::warn!("Shocker: {e}");
                        }
                        *me.last.lock().unwrap() = Some(result.unwrap_or_else(|e| e));
                    }
                    Job::Now(plan, link, reply) => {
                        let _ = reply.send(operate(&account, link, &plan, &mut usb));
                    }
                    Job::Find(link, reply) => {
                        let _ = reply.send(find(&account, link, &mut usb));
                    }
                }
            }
        });
        me
    }

    pub fn view(&self) -> AccountView {
        let a = self.account.lock().unwrap();
        AccountView {
            username: a.username.clone(),
            has_key: !a.apikey.is_empty(),
            has_token: !a.openshock_token.is_empty(),
            openshock_server: a.openshock_server.clone(),
            shockers: a
                .shockers
                .iter()
                .map(|s| ShockerView {
                    key: s.key.clone(),
                    link: s.link,
                    name: s.name.clone(),
                    label: label(s),
                    id: (s.link != ShockerLink::PiShockWeb).then(|| s.target.clone()),
                    role: s.role.clone(),
                })
                .collect(),
        }
    }

    pub fn ready(&self, link: ShockerLink) -> bool {
        self.account.lock().unwrap().ready(link)
    }

    /// Saves the login details that are set in `u`.
    pub fn save(&self, u: AccountUpdate) -> Result<(), String> {
        let server = u.openshock_server.as_deref().map(check_server).transpose()?;
        {
            let mut a = self.account.lock().unwrap();
            let t = |s: String| s.trim().to_string();
            if let Some(v) = u.username {
                a.username = t(v);
            }
            if let Some(v) = u.apikey {
                a.apikey = t(v);
            }
            if let Some(v) = u.openshock_token {
                a.openshock_token = t(v);
            }
            if let Some(v) = server {
                // Another server: its shockers are different ones.
                if v != a.openshock_server {
                    a.shockers.retain(|s| s.link != ShockerLink::OpenShock);
                }
                a.openshock_server = v;
            }
        }
        self.write()
    }

    /// Adds a shocker (a share code, a hub id, or an OpenShock id). Returns its key.
    pub fn add(&self, link: ShockerLink, target: String, name: String) -> Result<String, String> {
        let target = target.trim().to_string();
        if target.is_empty() {
            return Err("Which shocker? It needs a share code or an id.".into());
        }
        if link == ShockerLink::PiShockUsb && target.parse::<u32>().is_err() {
            return Err("A hub's shocker id is a number.".into());
        }
        let key = {
            let mut a = self.account.lock().unwrap();
            if a.shockers.iter().any(|s| s.link == link && s.target == target) {
                return Err("That shocker is already in the list.".into());
            }
            let key = new_key();
            let name = if name.trim().is_empty() { format!("Shocker {}", a.shockers.iter().filter(|s| s.link == link).count() + 1) } else { name.trim().to_string() };
            a.shockers.push(Shocker { key: key.clone(), link, target, name, role: ShockerRole::default() });
            key
        };
        self.write()?;
        Ok(key)
    }

    pub fn remove(&self, key: &str) -> Result<(), String> {
        self.account.lock().unwrap().shockers.retain(|s| s.key != key);
        self.write()
    }

    /// Renames a shocker and/or changes what it does.
    pub fn update(&self, key: &str, name: Option<String>, role: Option<ShockerRole>) -> Result<(), String> {
        {
            let mut a = self.account.lock().unwrap();
            let s = a.shockers.iter_mut().find(|s| s.key == key).ok_or("That shocker isn't in the list any more.")?;
            if let Some(n) = name.filter(|n| !n.trim().is_empty()) {
                s.name = n.trim().to_string();
            }
            if let Some(r) = role {
                s.role = r;
            }
        }
        self.write()
    }

    /// Writes the details, encrypted (nothing with --no-save).
    fn write(&self) -> Result<(), String> {
        let Some(p) = &self.path else { return Ok(()) };
        let a = self.account.lock().unwrap().clone();
        let plain = serde_json::to_vec(&a).map_err(|e| e.to_string())?;
        let sealed = crypt::protect(&plain).map_err(|e| format!("Couldn't encrypt the shocker details: {e}"))?;
        std::fs::write(p, sealed).map_err(|e| format!("Couldn't save the shocker details: {e}"))
    }

    /// One shocker's role (None: not in the list).
    pub fn role(&self, key: &str) -> Option<ShockerRole> {
        self.account.lock().unwrap().shockers.iter().find(|s| s.key == key).map(|s| s.role.clone())
    }

    /// Some shocker on this link that's on wants this feel.
    pub fn wanted(&self, link: ShockerLink, f: Feel) -> bool {
        self.account.lock().unwrap().shockers.iter().any(|s| s.link == link && s.role.wants(f))
    }

    /// Some shocker that wants this feel may shock.
    pub fn may_shock(&self, link: ShockerLink, f: Feel) -> bool {
        self.account.lock().unwrap().shockers.iter().any(|s| s.link == link && s.role.wants(f) && s.role.shocks)
    }

    /// Sends `cmd` (already through the limits) to every shocker on `link`
    /// that wants `f`; a shock goes only to the ones that may shock, the
    /// others get `vibrate` instead.
    pub fn send(&self, f: Feel, link: ShockerLink, cmd: PiCmd, vibrate: PiCmd) {
        let plan: Plan = {
            let a = self.account.lock().unwrap();
            a.shockers
                .iter()
                .filter(|s| s.link == link && s.role.wants(f))
                .map(|s| (s.clone(), if cmd.op == PiOp::Shock && !s.role.shocks { vibrate.safe() } else { cmd.safe() }))
                .collect()
        };
        if !plan.is_empty() {
            let _ = self.tx.lock().unwrap().send(Job::Send(plan, link, now_ms()));
        }
    }

    /// Stops whatever is running on every shocker of `link`, right away (USB and OpenShock).
    pub fn stop(&self, link: ShockerLink) {
        if link == ShockerLink::PiShockWeb {
            return;
        }
        let plan: Plan = self.account.lock().unwrap().shockers.iter().filter(|s| s.link == link).map(|s| (s.clone(), PiCmd::STOP)).collect();
        if !plan.is_empty() {
            let _ = self.tx.lock().unwrap().send(Job::Send(plan, link, now_ms()));
        }
    }

    /// Sends right away to one shocker and waits for the answer (the test buttons).
    pub fn operate_now(&self, key: &str, cmd: PiCmd) -> Result<String, String> {
        let s = self.account.lock().unwrap().shockers.iter().find(|s| s.key == key).cloned().ok_or("That shocker isn't in the list any more.")?;
        let (tx, rx) = channel();
        let link = s.link;
        self.tx.lock().unwrap().send(Job::Now(vec![(s, cmd.safe())], link, tx)).map_err(|e| e.to_string())?;
        rx.recv_timeout(Duration::from_secs(10)).map_err(|_| "No answer in time.".to_string())?
    }

    /// The shockers on the USB hub or the OpenShock account.
    pub fn find(&self, link: ShockerLink) -> Result<Vec<FoundShocker>, String> {
        let (tx, rx) = channel();
        self.tx.lock().unwrap().send(Job::Find(link, tx)).map_err(|e| e.to_string())?;
        rx.recv_timeout(Duration::from_secs(10)).map_err(|_| "No answer in time.".to_string())?
    }
}

/// Sends a plan: one request per PiShock share code, one line per hub
/// shocker, one OpenShock request for all of them.
fn operate(a: &Account, link: ShockerLink, plan: &Plan, usb: &mut Usb) -> Result<String, String> {
    if !a.login_ready(link) {
        return Err(match link {
            ShockerLink::PiShockWeb => "Fill in your PiShock username and API key first.",
            ShockerLink::PiShockUsb => "Add a shocker from the hub first.",
            ShockerLink::OpenShock => "Fill in your OpenShock API token first.",
        }
        .into());
    }
    if plan.is_empty() {
        return Err("No shocker to send to.".into());
    }
    match link {
        ShockerLink::OpenShock => openshock(a, plan),
        _ => {
            let mut said = Vec::new();
            let mut failed = false;
            for (s, cmd) in plan {
                let r = match link {
                    ShockerLink::PiShockWeb => pishock_web(a, &s.target, cmd.safe()),
                    _ => s.target.parse::<u32>().map_err(|_| "Bad hub id.".to_string()).and_then(|id| usb.operate(id, cmd.safe())),
                };
                failed |= r.is_err();
                said.push(format!("{}: {}", s.name, r.unwrap_or_else(|e| e)));
            }
            let text = said.join(" · ");
            if failed { Err(text) } else { Ok(text) }
        }
    }
}

fn find(a: &Account, link: ShockerLink, usb: &mut Usb) -> Result<Vec<FoundShocker>, String> {
    match link {
        ShockerLink::PiShockWeb => Err("PiShock's web API uses share codes: add one per shocker.".into()),
        ShockerLink::PiShockUsb => usb.shockers(),
        ShockerLink::OpenShock => openshock_shockers(a),
    }
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(5)))
        .http_status_as_error(false)
        .user_agent(concat!("PregnancyOSC/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}

/// One operation through PiShock's web API on one share code (whole seconds; no stop).
fn pishock_web(a: &Account, code: &str, cmd: PiCmd) -> Result<String, String> {
    let Some(op) = cmd.op.web_code() else { return Ok("PiShock's web API has no stop: it ends by itself.".into()) };
    let mut body = serde_json::json!({
        "Username": a.username,
        "Apikey": a.apikey,
        "Code": code,
        "Name": NAME,
        "Op": op,
        "Duration": cmd.secs(),
    });
    if cmd.op != PiOp::Beep {
        body["Intensity"] = cmd.intensity.into();
    }
    let text = agent()
        .post(PISHOCK_URL)
        .header("Content-Type", "application/json")
        .send(body.to_string())
        .map_err(|e| format!("Couldn't reach PiShock: {e}"))?
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("Couldn't read PiShock's answer: {e}"))?;
    let text = text.trim().to_string();
    if text.to_lowercase().contains("succeeded") { Ok(text) } else { Err(if text.is_empty() { "PiShock didn't answer.".into() } else { text }) }
}

/// One control request through OpenShock's API (`POST /2/shockers/control`), every shocker in it.
fn openshock(a: &Account, plan: &Plan) -> Result<String, String> {
    let shocks: Vec<_> = plan
        .iter()
        .map(|(s, cmd)| {
            let cmd = cmd.safe();
            serde_json::json!({
                "id": s.target,
                "type": cmd.op.openshock_name(),
                "intensity": cmd.intensity,
                "duration": cmd.ms.max(pregsys_core::haptics::MIN_MS),
                "exclusive": false,
            })
        })
        .collect();
    let body = serde_json::json!({ "shocks": shocks, "customName": NAME });
    let mut res = agent()
        .post(format!("{}/2/shockers/control", a.openshock_api()))
        .header("Open-Shock-Token", &a.openshock_token)
        .header("Content-Type", "application/json")
        .send(body.to_string())
        .map_err(|e| format!("Couldn't reach OpenShock at {}: {e}", a.openshock_api()))?;
    let status = res.status().as_u16();
    let text = res.body_mut().read_to_string().unwrap_or_default();
    match status {
        200..=299 => Ok(format!("OpenShock: sent to {}.", plan.iter().map(|(s, _)| s.name.as_str()).collect::<Vec<_>>().join(", "))),
        401 => Err("OpenShock didn't accept that API token. Check it at openshock.app (Settings, API tokens).".into()),
        _ => Err(format!("OpenShock said {status}: {}", short(&text))),
    }
}

/// The shockers on the OpenShock account: your own and ones shared with you.
fn openshock_shockers(a: &Account) -> Result<Vec<FoundShocker>, String> {
    if a.openshock_token.trim().is_empty() {
        return Err("Fill in your OpenShock API token first.".into());
    }
    let mut out: Vec<FoundShocker> = Vec::new();
    for endpoint in ["/1/shockers/own", "/1/shockers/shared"] {
        let mut res = agent()
            .get(format!("{}{endpoint}", a.openshock_api()))
            .header("Open-Shock-Token", &a.openshock_token)
            .call()
            .map_err(|e| format!("Couldn't reach OpenShock at {}: {e}", a.openshock_api()))?;
        let status = res.status().as_u16();
        let text = res.body_mut().read_to_string().unwrap_or_default();
        if !(200..300).contains(&status) {
            return Err(if status == 401 { "OpenShock didn't accept that API token. Check it at openshock.app (Settings, API tokens).".into() } else { format!("OpenShock said {status}: {}", short(&text)) });
        }
        let json: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        collect_shockers(json.get("data").unwrap_or(&json), "", &mut out);
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|s| seen.insert(s.id.clone()));
    Ok(out)
}

/// Every `shockers` list anywhere in OpenShock's answer (own and shared
/// answers are laid out differently), named after what holds them.
fn collect_shockers(v: &serde_json::Value, holder: &str, out: &mut Vec<FoundShocker>) {
    match v {
        serde_json::Value::Object(o) => {
            let name = o.get("name").and_then(|n| n.as_str()).unwrap_or(holder);
            if let Some(list) = o.get("shockers").and_then(|l| l.as_array()) {
                for s in list {
                    let Some(id) = s["id"].as_str().filter(|i| !i.trim().is_empty()) else { continue };
                    let own = s["name"].as_str().unwrap_or("Shocker");
                    out.push(FoundShocker {
                        id: id.to_string(),
                        name: if name.is_empty() { own.to_string() } else { format!("{name}: {own}") },
                        paused: s["isPaused"].as_bool().unwrap_or(false),
                    });
                }
            }
            for (k, child) in o {
                if k != "shockers" {
                    collect_shockers(child, name, out);
                }
            }
        }
        serde_json::Value::Array(items) => items.iter().for_each(|i| collect_shockers(i, holder, out)),
        _ => {}
    }
}

fn short(s: &str) -> String {
    let s = s.trim();
    if s.chars().count() > 160 { format!("{}…", s.chars().take(160).collect::<String>()) } else { s.to_string() }
}

/// A PiShock hub on USB, kept open between commands (opening a port can
/// restart some hubs, so it's opened once and again only after an error).
#[derive(Default)]
struct Usb {
    port: Option<Box<dyn serialport::SerialPort>>,
}

impl Usb {
    fn find_port() -> Result<String, String> {
        let ports = serialport::available_ports().map_err(|e| format!("Couldn't list USB ports: {e}"))?;
        ports
            .into_iter()
            .find(|p| matches!(&p.port_type, serialport::SerialPortType::UsbPort(u) if u.vid == USB_VID && USB_PIDS.contains(&u.pid)))
            .map(|p| p.port_name)
            .ok_or_else(|| "No PiShock hub found on USB. Plug it in, and close anything else using it.".into())
    }

    fn port(&mut self) -> Result<&mut Box<dyn serialport::SerialPort>, String> {
        if self.port.is_none() {
            let name = Self::find_port()?;
            let mut p = serialport::new(&name, USB_BAUD)
                .timeout(Duration::from_millis(200))
                .open()
                .map_err(|e| {
                    // Linux: serial ports belong to the dialout group (uucp on Arch).
                    let hint = if cfg!(target_os = "linux") && e.to_string().to_lowercase().contains("permission") {
                        " Add yourself to the dialout group (uucp on Arch), then log out and back in."
                    } else {
                        ""
                    };
                    format!("Couldn't open the hub on {name}: {e}.{hint}")
                })?;
            // Don't hold the hub in reset.
            let _ = p.write_data_terminal_ready(false);
            let _ = p.write_request_to_send(false);
            self.port = Some(p);
        }
        Ok(self.port.as_mut().unwrap())
    }

    fn write_line(&mut self, json: &serde_json::Value) -> Result<(), String> {
        let line = format!("{json}\n");
        let r = self.port().and_then(|p| p.write_all(line.as_bytes()).and_then(|_| p.flush()).map_err(|e| e.to_string()));
        if r.is_err() {
            self.port = None; // open again next time
        }
        r.map_err(|e| format!("Couldn't talk to the hub: {e}"))
    }

    /// One operation; the hub sends no answer, so "sent" is all we know.
    fn operate(&mut self, id: u32, cmd: PiCmd) -> Result<String, String> {
        let mut value = serde_json::json!({ "id": id, "op": cmd.op.usb_name(), "duration": if cmd.op == PiOp::Stop { 0 } else { cmd.ms } });
        if matches!(cmd.op, PiOp::Shock | PiOp::Vibrate) {
            value["intensity"] = cmd.intensity.into();
        }
        self.write_line(&serde_json::json!({ "cmd": "operate", "value": value }))?;
        Ok("Sent to the hub over USB.".into())
    }

    /// Asks the hub for its info (`TERMINALINFO:`) and reads its shockers.
    fn shockers(&mut self) -> Result<Vec<FoundShocker>, String> {
        let port = self.port()?;
        let _ = port.clear(serialport::ClearBuffer::Input);
        self.write_line(&serde_json::json!({ "cmd": "info" }))?;
        let deadline = Instant::now() + Duration::from_secs(4);
        let mut buf = Vec::new();
        let mut chunk = [0u8; 1024];
        while Instant::now() < deadline {
            let port = self.port()?;
            match port.read(&mut chunk) {
                Ok(n) if n > 0 => buf.extend_from_slice(&chunk[..n]),
                Ok(_) => {}
                Err(e) if e.kind() == std::io::ErrorKind::TimedOut => {}
                Err(e) => {
                    self.port = None;
                    return Err(format!("Couldn't read from the hub: {e}"));
                }
            }
            if let Some(found) = parse_terminal_info(&String::from_utf8_lossy(&buf)) {
                return Ok(found);
            }
        }
        Err("The hub didn't answer. Check it's a PiShock with V3 firmware.".into())
    }
}

/// The shockers in a hub's `TERMINALINFO:` line (None until a whole one has arrived).
fn parse_terminal_info(text: &str) -> Option<Vec<FoundShocker>> {
    let start = text.find("TERMINALINFO:")? + "TERMINALINFO:".len();
    let rest = &text[start..];
    // The JSON object: up to its matching closing brace.
    let open = rest.find('{')?;
    let mut depth = 0;
    let mut end = None;
    for (i, c) in rest[open..].char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    end = Some(open + i + 1);
                    break;
                }
            }
            _ => {}
        }
    }
    let json: serde_json::Value = serde_json::from_str(&rest[open..end?]).ok()?;
    Some(
        json["shockers"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|s| {
                let id = s["id"].as_u64()?;
                Some(FoundShocker { id: id.to_string(), name: format!("Shocker {id}"), paused: s["paused"].as_bool().unwrap_or(false) })
            })
            .collect(),
    )
}

/// Windows' DPAPI: only this Windows account (on this PC) can decrypt.
#[cfg(windows)]
mod crypt {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB};

    /// Mixed in, so other apps' DPAPI calls can't open it by accident.
    const ENTROPY: &[u8] = b"PregnancyOSC shocker details";

    fn blob(b: &[u8]) -> CRYPT_INTEGER_BLOB {
        CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as *mut u8 }
    }

    fn take(out: CRYPT_INTEGER_BLOB) -> Vec<u8> {
        let v = unsafe { std::slice::from_raw_parts(out.pbData, out.cbData as usize) }.to_vec();
        unsafe { LocalFree(out.pbData as _) };
        v
    }

    pub fn protect(plain: &[u8]) -> Result<Vec<u8>, String> {
        let (input, entropy) = (blob(plain), blob(ENTROPY));
        let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
        let ok = unsafe { CryptProtectData(&input, std::ptr::null(), &entropy, std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out) };
        if ok == 0 { Err(std::io::Error::last_os_error().to_string()) } else { Ok(take(out)) }
    }

    pub fn unprotect(sealed: &[u8]) -> Result<Vec<u8>, String> {
        let (input, entropy) = (blob(sealed), blob(ENTROPY));
        let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
        let ok = unsafe { CryptUnprotectData(&input, std::ptr::null_mut(), &entropy, std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out) };
        if ok == 0 { Err(std::io::Error::last_os_error().to_string()) } else { Ok(take(out)) }
    }
}

/// Linux: the details live in the desktop's keyring (Secret Service: GNOME
/// Keyring, KWallet), which only this user can open. `shocker.dat` then only
/// holds a marker saying so. No keyring running: refuse to save, never plain text.
#[cfg(target_os = "linux")]
mod crypt {
    use secret_service::blocking::SecretService;
    use secret_service::EncryptionType;
    use std::collections::HashMap;

    /// What `shocker.dat` holds on Linux.
    const MARK: &[u8] = b"PregnancyOSC: in the keyring (v1)";

    fn attrs() -> HashMap<&'static str, &'static str> {
        HashMap::from([("application", "pregnancy-osc"), ("kind", "shocker-details")])
    }

    fn connect() -> Result<SecretService<'static>, String> {
        SecretService::connect(EncryptionType::Dh)
            .map_err(|e| format!("no keyring found (KWallet or GNOME Keyring needs to be running): {e}"))
    }

    pub fn protect(plain: &[u8]) -> Result<Vec<u8>, String> {
        let ss = connect()?;
        // A fresh KWallet has no wallet (no default collection) yet: use any
        // there is, or ask for one (KWallet shows its "new wallet" prompt).
        let col = ss
            .get_default_collection()
            .or_else(|_| ss.get_any_collection())
            .or_else(|_| ss.create_collection("Default keyring", "default"))
            .map_err(|e| format!("the keyring has no wallet to use: {e}"))?;
        col.ensure_unlocked().map_err(|e| format!("the keyring is locked: {e}"))?;
        col.create_item("Pregnancy OSC shocker details", attrs(), plain, true, "application/json")
            .map_err(|e| format!("the keyring refused it: {e}"))?;
        Ok(MARK.to_vec())
    }

    pub fn unprotect(sealed: &[u8]) -> Result<Vec<u8>, String> {
        if sealed != MARK {
            return Err("not saved in the keyring".into());
        }
        let ss = connect()?;
        let found = ss.search_items(attrs()).map_err(|e| e.to_string())?;
        let item = found.unlocked.into_iter().chain(found.locked).next().ok_or("they're missing from the keyring")?;
        item.ensure_unlocked().map_err(|e| format!("the keyring is locked: {e}"))?;
        item.get_secret().map_err(|e| e.to_string())
    }
}

/// Elsewhere there's no DPAPI or keyring: refuse to save rather than write plain text.
#[cfg(not(any(windows, target_os = "linux")))]
mod crypt {
    pub fn protect(_: &[u8]) -> Result<Vec<u8>, String> {
        Err("saving them encrypted only works on Windows so far".into())
    }

    pub fn unprotect(_: &[u8]) -> Result<Vec<u8>, String> {
        Err("encrypted details only work on Windows so far".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_hubs_shockers() {
        let text = "boot...\nTERMINALINFO: {\"version\":\"3.1\",\"type\":4,\"clientId\":621,\"shockers\":[{\"id\":420,\"type\":1,\"paused\":false},{\"id\":7,\"type\":0,\"paused\":true}],\"networks\":[]}\n";
        let found = parse_terminal_info(text).unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!((found[0].id.as_str(), found[1].paused), ("420", true));
        // Half a line: wait for the rest.
        assert!(parse_terminal_info("TERMINALINFO: {\"shockers\":[{\"id\":4").is_none());
        assert!(parse_terminal_info("nothing here").is_none());
    }

    #[cfg(windows)]
    #[test]
    fn details_are_encrypted_and_come_back() {
        let plain = br#"{"apikey":"secret-key-123"}"#;
        let sealed = crypt::protect(plain).unwrap();
        assert!(!sealed.windows(b"secret-key-123".len()).any(|w| w == b"secret-key-123"), "no plain text on disk");
        assert_eq!(crypt::unprotect(&sealed).unwrap(), plain);
        assert!(crypt::unprotect(b"not sealed").is_err());
    }

    /// Needs a running, unlocked keyring (writes a real item):
    /// `cargo test -- --ignored keyring`.
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore]
    fn details_go_to_the_keyring_and_come_back() {
        let plain = br#"{"apikey":"secret-key-123"}"#;
        let sealed = crypt::protect(plain).unwrap();
        assert!(!sealed.windows(b"secret-key-123".len()).any(|w| w == b"secret-key-123"), "no plain text on disk");
        assert_eq!(crypt::unprotect(&sealed).unwrap(), plain);
        assert!(crypt::unprotect(b"not sealed").is_err());
    }

    #[test]
    fn finds_own_and_shared_openshock_shockers() {
        let own = serde_json::json!([{ "id": "hub1", "name": "Desk hub", "shockers": [{ "id": "s1", "name": "Left", "isPaused": false }] }]);
        let shared = serde_json::json!([{ "id": "u2", "name": "Friend", "devices": [{ "id": "hub2", "name": "Their hub", "shockers": [{ "id": "s2", "name": "Main", "isPaused": true }] }] }]);
        let mut out = Vec::new();
        collect_shockers(&own, "", &mut out);
        collect_shockers(&shared, "", &mut out);
        assert_eq!(out.iter().map(|s| (s.id.as_str(), s.name.as_str())).collect::<Vec<_>>(), vec![("s1", "Desk hub: Left"), ("s2", "Their hub: Main")]);
        assert!(out[1].paused);
    }

    #[test]
    fn custom_openshock_server() {
        assert_eq!(check_server("  https://shock.example.com/ ").unwrap(), "https://shock.example.com");
        assert_eq!(check_server("http://192.168.1.20:5000").unwrap(), "http://192.168.1.20:5000");
        assert_eq!(check_server("").unwrap(), "");
        assert!(check_server("shock.example.com").is_err());
        assert!(check_server("https://").is_err());
        assert_eq!(Account::default().openshock_api(), OPENSHOCK_API);
        let a = Account { openshock_server: "https://my.server/".into(), ..Default::default() };
        assert_eq!(a.openshock_api(), "https://my.server");
    }

    #[test]
    fn each_link_needs_its_own_details() {
        let mut a = Account { usb_shocker: Some(420), code: "ABC123".into(), ..Default::default() };
        a.migrate();
        assert_eq!(a.shockers.len(), 2, "the old single shockers move into the list");
        assert!(a.shockers.iter().all(|s| !s.role.shocks), "and never shock until allowed");
        assert!(a.ready(ShockerLink::PiShockUsb));
        assert!(!a.ready(ShockerLink::PiShockWeb), "PiShock web still needs the login");
        a.username = "me".into();
        a.apikey = "k".into();
        assert!(a.ready(ShockerLink::PiShockWeb));
        assert!(!a.ready(ShockerLink::OpenShock));
        // Old fields aren't written back.
        let json = serde_json::to_string(&a).unwrap();
        assert!(!json.contains("usbShocker") && !json.contains("\"code\""));
    }

    #[test]
    fn each_shocker_feels_what_it_is_set_to() {
        use pregsys_core::movement::KickStrength;
        let r = ShockerRole { kicks: false, ..Default::default() };
        assert!(!r.wants(Feel::Kick(KickStrength::Strong)));
        assert!(r.wants(Feel::Birth));
        assert!(!ShockerRole { on: false, ..Default::default() }.wants(Feel::Birth));
    }
}
