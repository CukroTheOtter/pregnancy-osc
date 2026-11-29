//! PiShock (Settings > Feel it): the account details and a sender.
//!
//! The details (username, API key, share code) live in `pishock.json` next to
//! the save, never in the save itself, so backups, exports and Copy details
//! never have them. The UI only ever gets the key back as "saved".
//!
//! Safety: every command is one PiShock operation with a fixed length (the
//! device stops by itself, so the app closing or crashing can't leave it on).
//! One at a time, never retried, and dropped if it would be late
//! (`PI_STALE_MS`). Limits are in `pregsys_core::haptics`; shocks need arming
//! each run (`armed`, never saved) and VRChat's Safe Mode disarms them.

use pregsys_core::haptics::{PiCmd, PiOp, PI_STALE_MS};
use pregsys_core::now_ms;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{channel, Sender};
use std::sync::Mutex;
use std::time::Duration;

/// Shown in the PiShock logs as who sent it.
const NAME: &str = "PregnancyOSC";
const URL: &str = "https://do.pishock.com/api/apioperate/";
const FILE: &str = "pishock.json";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Account {
    pub username: String,
    pub apikey: String,
    pub code: String,
}

impl Account {
    fn ready(&self) -> bool {
        !self.username.trim().is_empty() && !self.apikey.trim().is_empty() && !self.code.trim().is_empty()
    }
}

/// What the UI sees (never the key).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountView {
    pub username: String,
    pub code: String,
    pub has_key: bool,
}

pub struct PiShock {
    account: Mutex<Account>,
    /// None: --no-save (kept in memory only).
    path: Option<PathBuf>,
    tx: Mutex<Sender<(PiCmd, i64)>>,
    /// Shocks are armed for this run (Settings > Feel it). Never saved.
    pub armed: AtomicBool,
    /// The last thing PiShock said (or why it couldn't be reached).
    pub last: Mutex<Option<String>>,
}

impl PiShock {
    pub fn new(dir: PathBuf, read_only: bool) -> std::sync::Arc<Self> {
        let path = dir.join(FILE);
        let account = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let (tx, rx) = channel::<(PiCmd, i64)>();
        let me = std::sync::Arc::new(Self {
            account: Mutex::new(account),
            path: (!read_only).then_some(path),
            tx: Mutex::new(tx),
            armed: AtomicBool::new(false),
            last: Mutex::new(None),
        });
        let weak = std::sync::Arc::downgrade(&me);
        let _ = std::thread::Builder::new().name("pishock".into()).spawn(move || {
            while let Ok((cmd, at)) = rx.recv() {
                let Some(me) = weak.upgrade() else { return };
                // Late (the last one was slow): skip it, never fire out of time.
                if now_ms() - at > PI_STALE_MS {
                    log::info!("PiShock: skipped a late {:?}", cmd.op);
                    continue;
                }
                let account = me.account.lock().unwrap().clone();
                let result = operate(&account, cmd);
                if let Err(e) = &result {
                    log::warn!("PiShock: {e}");
                }
                *me.last.lock().unwrap() = Some(result.unwrap_or_else(|e| e));
            }
        });
        me
    }

    pub fn view(&self) -> AccountView {
        let a = self.account.lock().unwrap();
        AccountView { username: a.username.clone(), code: a.code.clone(), has_key: !a.apikey.is_empty() }
    }

    pub fn ready(&self) -> bool {
        self.account.lock().unwrap().ready()
    }

    /// Saves the details. `apikey` None keeps the saved one.
    pub fn save(&self, username: String, apikey: Option<String>, code: String) -> Result<(), String> {
        let a = {
            let mut a = self.account.lock().unwrap();
            a.username = username.trim().to_string();
            a.code = code.trim().to_string();
            if let Some(k) = apikey {
                a.apikey = k.trim().to_string();
            }
            a.clone()
        };
        if let Some(p) = &self.path {
            let text = serde_json::to_string_pretty(&a).map_err(|e| e.to_string())?;
            std::fs::write(p, text).map_err(|e| format!("Couldn't save the PiShock details: {e}"))?;
        }
        Ok(())
    }

    /// Queues a command (already through the limits).
    pub fn send(&self, cmd: PiCmd) {
        let _ = self.tx.lock().unwrap().send((cmd.safe(), now_ms()));
    }

    /// Sends right away and waits for PiShock's answer (the test buttons).
    pub fn operate_now(&self, cmd: PiCmd) -> Result<String, String> {
        let account = self.account.lock().unwrap().clone();
        operate(&account, cmd.safe())
    }
}

/// One operation through PiShock's HTTP API.
fn operate(a: &Account, cmd: PiCmd) -> Result<String, String> {
    if !a.ready() {
        return Err("Fill in your PiShock username, API key and share code first.".into());
    }
    let cmd = cmd.safe();
    let mut body = serde_json::json!({
        "Username": a.username,
        "Apikey": a.apikey,
        "Code": a.code,
        "Name": NAME,
        "Op": cmd.op.code(),
        "Duration": cmd.secs,
    });
    if cmd.op != PiOp::Beep {
        body["Intensity"] = cmd.intensity.into();
    }
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(5)))
        .http_status_as_error(false)
        .user_agent(concat!("PregnancyOSC/", env!("CARGO_PKG_VERSION")))
        .build()
        .into();
    let text = agent
        .post(URL)
        .header("Content-Type", "application/json")
        .send(body.to_string())
        .map_err(|e| format!("Couldn't reach PiShock: {e}"))?
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("Couldn't read PiShock's answer: {e}"))?;
    let text = text.trim().to_string();
    if text.to_lowercase().contains("succeeded") { Ok(text) } else { Err(if text.is_empty() { "PiShock didn't answer.".into() } else { text }) }
}
