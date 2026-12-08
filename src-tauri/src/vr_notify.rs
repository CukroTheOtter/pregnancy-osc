//! Notifications in your headset (Settings > Notifications > In VR): every
//! notification the app shows also goes to XSOverlay and OVR Toolkit while
//! they run, or else to SteamVR's own notifications (the fallback, sent by the
//! SteamVR thread, see `steamvr`). Where it goes: `VrNotices::targets`.
//!
//! - XSOverlay: its WebSocket API at ws://127.0.0.1:42070 (`SendNotification`),
//!   on Windows and Linux. Its old UDP API (42069) only when the WebSocket
//!   isn't there (older XSOverlay).
//! - OVR Toolkit: its WebSocket API at ws://127.0.0.1:11450/api.

use crate::state::Shared;
use base64::Engine as _;
use pregsys_core::model::{VrApps, VrTarget};
use serde_json::{json, Value};
use std::net::{SocketAddr, TcpStream, UdpSocket};
use std::time::{Duration, Instant};

const XSOVERLAY_WS_PORT: u16 = 42070;
/// `client` names us to XSOverlay (it routes replies by it).
const XSOVERLAY_WS_URL: &str = "ws://127.0.0.1:42070/?client=PregnancyOSC";
const XSOVERLAY_UDP: &str = "127.0.0.1:42069";
const OVR_TOOLKIT_PORT: u16 = 11450;
const OVR_TOOLKIT_URL: &str = "ws://127.0.0.1:11450/api";
/// Shown with the notification in XSOverlay.
const ICON: &[u8] = include_bytes!("../icons/128x128.png");
/// SteamVR notices waiting longer than this (SteamVR not connected yet) are dropped.
pub const STEAMVR_QUEUE_MAX_AGE: Duration = Duration::from_secs(15);

fn listening(port: u16) -> bool {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    TcpStream::connect_timeout(&addr, Duration::from_millis(150)).is_ok()
}

/// OVR Toolkit's notification API is answering.
pub fn ovr_toolkit_listening() -> bool {
    listening(OVR_TOOLKIT_PORT)
}

/// XSOverlay's WebSocket API is answering (counts as running whatever its
/// process is called, e.g. a native Linux build).
pub fn xsoverlay_listening() -> bool {
    listening(XSOVERLAY_WS_PORT)
}

/// What's running right now (from the engine's process check).
fn running(shared: &Shared) -> VrApps {
    let st = shared.status.lock().unwrap();
    VrApps { xsoverlay: st.xsoverlay_running, ovr_toolkit: st.ovr_toolkit_running, steamvr: st.steamvr_running }
}

/// Where a notification would go right now.
pub fn targets(shared: &Shared) -> Vec<VrTarget> {
    let settings = shared.data.lock().unwrap().settings.vr_notices.clone();
    settings.targets(running(shared))
}

/// Shows a notification in your headset, wherever the settings say, and
/// returns where (empty: nowhere, so the desktop one should show). Never
/// blocks: overlay tools get it from a short-lived thread.
pub fn send(shared: &Shared, title: &str, body: &str) -> Vec<VrTarget> {
    let targets = targets(shared);
    for &target in &targets {
        let (title, body) = (title.to_string(), body.to_string());
        match target {
            VrTarget::Steamvr => queue_steamvr(shared, &title, &body),
            other => {
                let _ = std::thread::Builder::new().name("vr-notify".into()).spawn(move || {
                    if let Err(e) = send_to(other, &title, &body) {
                        log::warn!("VR notification ({other:?}): {e}");
                    }
                });
            }
        }
    }
    targets
}

/// Sends to one overlay tool now (SteamVR goes through the queue instead).
pub fn send_to(target: VrTarget, title: &str, body: &str) -> Result<(), String> {
    match target {
        VrTarget::Xsoverlay => xsoverlay(title, body),
        VrTarget::OvrToolkit => ovr_toolkit(title, body),
        VrTarget::Steamvr => Err("SteamVR notices go through the SteamVR thread".into()),
    }
}

/// Hands a notice to the SteamVR thread (it shows them while connected).
pub fn queue_steamvr(shared: &Shared, title: &str, body: &str) {
    let text = if body.is_empty() { title.to_string() } else { format!("{title}\n{body}") };
    let mut q = shared.vr_notice_queue.lock().unwrap();
    q.retain(|(_, at)| at.elapsed() < STEAMVR_QUEUE_MAX_AGE);
    q.push((text, Instant::now()));
}

/// XSOverlay's notification object (the same fields over WebSocket and UDP).
fn xsoverlay_notification(title: &str, body: &str) -> Value {
    json!({
        "type": 1,
        "title": title,
        "content": body,
        "height": if body.is_empty() { 80.0 } else { 120.0 },
        "timeout": 5.0,
        "volume": 0.5,
        "audioPath": "default",
        "opacity": 1.0,
        "useBase64Icon": true,
        "icon": base64::engine::general_purpose::STANDARD.encode(ICON),
        "sourceApp": "Pregnancy OSC",
    })
}

/// The WebSocket message: `jsonData` is the notification as a JSON *string*.
fn xsoverlay_ws_message(title: &str, body: &str) -> String {
    json!({
        "sender": "PregnancyOSC",
        "target": "xsoverlay",
        "command": "SendNotification",
        "jsonData": xsoverlay_notification(title, body).to_string(),
        "rawData": null,
    })
    .to_string()
}

fn xsoverlay(title: &str, body: &str) -> Result<(), String> {
    match ws_send(XSOVERLAY_WS_URL, xsoverlay_ws_message(title, body)) {
        Ok(()) => Ok(()),
        // No WebSocket: an older XSOverlay, try its old UDP API.
        Err(ws_err) => {
            let mut msg = xsoverlay_notification(title, body);
            msg["messageType"] = json!(1);
            let socket = UdpSocket::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
            socket.send_to(msg.to_string().as_bytes(), XSOVERLAY_UDP).map_err(|e| format!("{ws_err}; UDP: {e}"))?;
            Ok(())
        }
    }
}

fn ovr_toolkit(title: &str, body: &str) -> Result<(), String> {
    let inner = json!({ "title": title, "body": body, "icon": null }).to_string();
    ws_send(OVR_TOOLKIT_URL, json!({ "messageType": "SendNotification", "json": inner }).to_string())
}

/// Opens a WebSocket on this PC, sends one text message and closes it.
fn ws_send(url: &str, msg: String) -> Result<(), String> {
    let (mut ws, _) = tungstenite::connect(url).map_err(|e| e.to_string())?;
    ws.send(tungstenite::Message::text(msg)).map_err(|e| e.to_string())?;
    let _ = ws.close(None);
    // Let the close finish (the app answers it), but don't wait long.
    if let tungstenite::stream::MaybeTlsStream::Plain(s) = ws.get_ref() {
        let _ = s.set_read_timeout(Some(Duration::from_millis(500)));
    }
    while ws.read().is_ok() {}
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xsoverlay_gets_its_websocket_shape() {
        let msg: Value = serde_json::from_str(&xsoverlay_ws_message("Kick!", "A little one")).unwrap();
        assert_eq!(msg["target"], "xsoverlay");
        assert_eq!(msg["command"], "SendNotification");
        // jsonData is a string holding JSON, not a nested object.
        let inner: Value = serde_json::from_str(msg["jsonData"].as_str().unwrap()).unwrap();
        assert_eq!((inner["title"].as_str(), inner["content"].as_str(), inner["type"].as_i64()), (Some("Kick!"), Some("A little one"), Some(1)));
    }

    #[test]
    fn ws_send_delivers_one_message() {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        let got = std::thread::spawn(move || {
            let (stream, _) = server.accept().unwrap();
            let mut ws = tungstenite::accept(stream).unwrap();
            ws.read().unwrap().into_text().unwrap().to_string()
        });
        ws_send(&format!("ws://127.0.0.1:{port}/?client=PregnancyOSC"), xsoverlay_ws_message("Hi", "")).unwrap();
        let msg: Value = serde_json::from_str(&got.join().unwrap()).unwrap();
        assert_eq!(msg["command"], "SendNotification");
    }
}
