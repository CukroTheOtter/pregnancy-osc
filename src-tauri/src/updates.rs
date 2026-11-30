//! Updates from the GitHub releases (signed, checked by tauri-plugin-updater).

use crate::state::{EngineCmd, Shared};
use serde::Serialize;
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
}

#[tauri::command]
pub fn app_version(app: AppHandle) -> String {
    app.package_info().version.to_string()
}

#[tauri::command]
pub async fn check_update(app: AppHandle, pending: State<'_, Pending>) -> Result<Option<UpdateInfo>, String> {
    let update = app
        .updater()
        .map_err(|e| e.to_string())?
        .check()
        .await
        .map_err(|e| format!("Could not check for updates: {e}"))?;
    let info = update.as_ref().map(|u| UpdateInfo { version: u.version.clone(), notes: u.body.clone() });
    *pending.0.lock().unwrap() = update;
    Ok(info)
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

/// The releases page; a version's notes are its release text (the tag's message).
const REPO: &str = "https://github.com/CukroTheOtter/pregnancy-osc";
const RELEASES: &str = "https://github.com/CukroTheOtter/pregnancy-osc/releases";
const RELEASE_API: &str = "https://api.github.com/repos/CukroTheOtter/pregnancy-osc/releases/tags/v";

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
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(10)))
            .user_agent(concat!("PregnancyOSC/", env!("CARGO_PKG_VERSION")))
            .build()
            .into();
        let mut res = match agent.get(format!("{RELEASE_API}{version}")).header("Accept", "application/vnd.github+json").call() {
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
}
