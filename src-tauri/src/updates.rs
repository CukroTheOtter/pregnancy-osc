//! Updates from the GitHub releases (signed, checked by tauri-plugin-updater).

use crate::state::{EngineCmd, Shared};
use serde::Serialize;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};

/// The update found by the last check, ready to install.
#[derive(Default)]
pub struct Pending(Mutex<Option<Update>>);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    version: String,
    notes: Option<String>,
    /// A beta (a pre-release on GitHub).
    beta: bool,
}

/// An update check. `beta_over`: betas were asked for but there's no beta newer
/// than the latest release (none yet, or it came out as a release), so the UI
/// turns the beta channel off: each beta is opt-in.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheck {
    update: Option<UpdateInfo>,
    beta_over: bool,
}

#[tauri::command]
pub fn app_version(app: AppHandle) -> String {
    app.package_info().version.to_string()
}

/// Checks the latest release, or with `beta` the newest beta when it's newer
/// than the latest release (each release's signed `latest.json`).
#[tauri::command]
pub async fn check_update(app: AppHandle, pending: State<'_, Pending>, beta: bool) -> Result<UpdateCheck, String> {
    let mut builder = app.updater_builder();
    let mut beta_over = false;
    if beta {
        match newest_beta().await? {
            Some(tag) => {
                let url = format!("{RELEASES}/download/{tag}/latest.json").parse().map_err(|e| format!("{e}"))?;
                builder = builder.endpoints(vec![url]).map_err(|e| e.to_string())?;
            }
            None => beta_over = true,
        }
    }
    let update = builder
        .build()
        .map_err(|e| e.to_string())?
        .check()
        .await
        .map_err(|e| format!("Could not check for updates: {e}"))?;
    let info = update.as_ref().map(|u| UpdateInfo {
        version: u.version.clone(),
        notes: u.body.clone(),
        beta: semver::Version::parse(&u.version).is_ok_and(|v| !v.pre.is_empty()),
    });
    *pending.0.lock().unwrap() = update;
    Ok(UpdateCheck { update: info, beta_over })
}

/// The tag of the newest beta on GitHub, if it's newer than the newest release.
async fn newest_beta() -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let mut res = agent()
            .get(format!("{RELEASE_LIST}?per_page=30"))
            .header("Accept", "application/vnd.github+json")
            .call()
            .map_err(|e| format!("Could not check for betas: {e}"))?;
        let text = res.body_mut().read_to_string().map_err(|e| e.to_string())?;
        let json: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        let list: Vec<(String, bool)> = json
            .as_array()
            .map(|a| {
                a.iter()
                    .filter(|r| !r["draft"].as_bool().unwrap_or(true))
                    .filter_map(|r| Some((r["tag_name"].as_str()?.to_string(), r["prerelease"].as_bool()?)))
                    .collect()
            })
            .unwrap_or_default();
        Ok(pick_beta(&list))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// From (tag, pre-release) pairs: the newest beta's tag, if it's newer than every
/// release. Tags that aren't `v` + a version are skipped.
fn pick_beta(list: &[(String, bool)]) -> Option<String> {
    let ver = |tag: &str| tag.strip_prefix('v').and_then(|v| semver::Version::parse(v).ok());
    let newest = |pre: bool| list.iter().filter(|(_, p)| *p == pre).filter_map(|(t, _)| Some((ver(t)?, t))).max_by(|a, b| a.0.cmp(&b.0));
    let (beta, tag) = newest(true)?;
    match newest(false) {
        Some((release, _)) if release >= beta => None,
        _ if !plain(tag) => None,
        _ => Some(tag.clone()),
    }
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .user_agent(concat!("PregnancyOSC/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}

#[tauri::command]
pub async fn install_update(app: AppHandle, pending: State<'_, Pending>) -> Result<(), String> {
    let update = pending.0.lock().unwrap().take().ok_or("No update to install. Check again.")?;
    let bytes = update
        .download(|_, _| {}, || {})
        .await
        .map_err(|e| format!("Could not download the update: {e}"))?;

    // The installer closes the app, so hand the avatar back and save first.
    let shared = app.state::<Arc<Shared>>().inner().clone();
    // The relaunch gets the first start's arguments (--autostart, --tray), which can
    // keep it in the tray: note that the window was open, so it opens again.
    if app.get_webview_window("main").is_some_and(|w| w.is_visible().unwrap_or(false)) {
        remember_window_open(&shared.data_dir);
    }
    shared.quitting.store(true, Ordering::SeqCst);
    let (tx, rx) = mpsc::channel();
    shared.send(EngineCmd::Shutdown(tx));
    let _ = rx.recv_timeout(Duration::from_secs(3));
    let _ = shared.save_if_dirty();

    if let Err(e) = update.install(bytes) {
        log::error!("Could not install the update: {e}");
    }
    // Windows exits inside install(); elsewhere (or if it failed) start again.
    app.restart();
}

/// Marks that the window was open when an update started (see `install_update`).
const WINDOW_OPEN_MARK: &str = "window-open-for-update";

fn remember_window_open(dir: &Path) {
    let _ = std::fs::write(dir.join(WINDOW_OPEN_MARK), b"");
}

/// At start-up: was the window open when an update closed the app? Reads the
/// mark once (and removes it); one older than 15 minutes (a failed update) doesn't count.
pub fn take_window_open(dir: &Path) -> bool {
    let path = dir.join(WINDOW_OPEN_MARK);
    let fresh = std::fs::metadata(&path)
        .and_then(|m| m.modified())
        .is_ok_and(|t| t.elapsed().is_ok_and(|age| age < Duration::from_secs(15 * 60)));
    let _ = std::fs::remove_file(&path);
    fresh
}

/// The releases page; a version's notes are its release text (the tag's message).
const REPO: &str = "https://github.com/CukroTheOtter/pregnancy-osc";
const RELEASES: &str = "https://github.com/CukroTheOtter/pregnancy-osc/releases";
const RELEASE_API: &str = "https://api.github.com/repos/CukroTheOtter/pregnancy-osc/releases/tags/v";
const RELEASE_LIST: &str = "https://api.github.com/repos/CukroTheOtter/pregnancy-osc/releases";

/// Only plain versions like 0.18.0 go into a URL.
fn plain(version: &str) -> bool {
    !version.is_empty() && version.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
}

/// What's new in a version (the What's new pop-up): its release notes from GitHub,
/// or None if that version has no release (a local build).
#[tauri::command]
pub async fn release_notes(version: String) -> Result<Option<String>, String> {
    if !plain(&version) {
        return Ok(None);
    }
    tauri::async_runtime::spawn_blocking(move || {
        let mut res = match agent().get(format!("{RELEASE_API}{version}")).header("Accept", "application/vnd.github+json").call() {
            Ok(r) => r,
            Err(ureq::Error::StatusCode(404)) => return Ok(None),
            Err(e) => return Err(format!("Could not get the notes: {e}")),
        };
        let text = res.body_mut().read_to_string().map_err(|e| e.to_string())?;
        let json: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        Ok(json["body"].as_str().map(str::trim).filter(|b| !b.is_empty()).map(String::from))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// A link from the release notes may open only if it's into this project's GitHub.
fn project_link(url: &str) -> bool {
    url.starts_with(&format!("{REPO}/")) && !url.contains(char::is_whitespace)
}

/// Opens a link from the What's new notes (only into this project's GitHub).
#[tauri::command]
pub fn open_note_link(app: AppHandle, url: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    if !project_link(&url) {
        return Err("Only links to the app's own GitHub page open from here.".into());
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

/// Opens the app's GitHub page (the What's new pop-up's "Star it" link).
#[tauri::command]
pub fn open_repo_page(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener().open_url(REPO, None::<&str>).map_err(|e| e.to_string())
}

/// VRChat feature requests that would help the app (Settings > Help the app), by id
/// (the same ids as `VOTES` in Settings.svelte).
const VOTES: &[(&str, &str)] = &[("contact-log", "https://feedback.vrchat.com/feature-requests/p/logs-should-report-more-contact-info")];

/// Opens one of `VOTES` on VRChat's feedback site.
#[tauri::command]
pub fn open_vote_page(app: AppHandle, id: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let (_, url) = VOTES.iter().find(|(v, _)| *v == id).ok_or("Unknown page.")?;
    app.opener().open_url(*url, None::<&str>).map_err(|e| e.to_string())
}

/// Opens a version's release on GitHub, or the list of all of them.
#[tauri::command]
pub fn open_release_page(app: AppHandle, version: Option<String>) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let url = match version.filter(|v| plain(v)) {
        Some(v) => format!("{RELEASES}/tag/v{v}"),
        None => RELEASES.to_string(),
    };
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn note_links_only_open_into_the_project() {
        assert!(project_link("https://github.com/CukroTheOtter/pregnancy-osc/blob/main/docs/feel-it.md"));
        assert!(!project_link("https://github.com/CukroTheOtter/pregnancy-osc-evil/x"));
        assert!(!project_link("https://example.com/"));
        assert!(!project_link("https://github.com/CukroTheOtter/pregnancy-osc/x y"));
    }

    fn tags(list: &[(&str, bool)]) -> Vec<(String, bool)> {
        list.iter().map(|(t, p)| (t.to_string(), *p)).collect()
    }

    #[test]
    fn a_beta_only_while_it_is_newer_than_the_release() {
        // A beta newer than the release: offered.
        assert_eq!(pick_beta(&tags(&[("v0.19.3", false), ("v0.20.0-beta.2", true), ("v0.20.0-beta.1", true)])), Some("v0.20.0-beta.2".into()));
        // That beta came out as a release: over.
        assert_eq!(pick_beta(&tags(&[("v0.20.0", false), ("v0.20.0-beta.2", true)])), None);
        // No beta at all: over.
        assert_eq!(pick_beta(&tags(&[("v0.19.3", false)])), None);
        // Odd tags are skipped.
        assert_eq!(pick_beta(&tags(&[("v0.19.3", false), ("nightly", true), ("v0.21.0-beta.1 x", true)])), None);
    }

    #[test]
    fn the_window_opens_again_after_an_update() {
        let dir = std::env::temp_dir().join(format!("pregsys-window-mark-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(!take_window_open(&dir), "no mark: as the arguments say");
        remember_window_open(&dir);
        assert!(take_window_open(&dir), "open before the update");
        assert!(!take_window_open(&dir), "only once");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
