// <wtl> project: orca | file: crates/players/src/attach/liminal_window_tests.rs | author: watchthelight </wtl>
//! The tests of liminal_window.rs, against a debugging port made up on the loopback address:
//! the browser's two JSON pages and a WebSocket that answers the few calls Orca makes.

use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use super::*;

#[derive(Default)]
struct Mock {
    /// The script was handed over and the page loaded again.
    reloaded: bool,
    /// What the page's script has kept.
    view: Value,
    /// Chrome sends this when the listener closes the tab.
    detach: bool,
    /// The calls, by name, in order.
    calls: Vec<String>,
}

type Shared = Arc<Mutex<Mock>>;

fn text_frame(text: &str) -> Vec<u8> {
    let bytes = text.as_bytes();
    let mut frame = vec![0x81];
    match bytes.len() {
        n if n < 126 => frame.push(n as u8),
        n if n < 65536 => {
            frame.push(126);
            frame.extend_from_slice(&(n as u16).to_be_bytes());
        }
        n => {
            frame.push(127);
            frame.extend_from_slice(&(n as u64).to_be_bytes());
        }
    }
    frame.extend_from_slice(bytes);
    frame
}

async fn client_frame(stream: &mut TcpStream) -> Option<String> {
    let mut start = [0u8; 2];
    stream.read_exact(&mut start).await.ok()?;
    let mut length = u64::from(start[1] & 0x7F);
    if length == 126 {
        let mut wide = [0u8; 2];
        stream.read_exact(&mut wide).await.ok()?;
        length = u64::from(u16::from_be_bytes(wide));
    } else if length == 127 {
        let mut wide = [0u8; 8];
        stream.read_exact(&mut wide).await.ok()?;
        length = u64::from_be_bytes(wide);
    }
    let mut mask = [0u8; 4];
    stream.read_exact(&mut mask).await.ok()?;
    let mut payload = vec![0u8; length as usize];
    stream.read_exact(&mut payload).await.ok()?;
    for (i, byte) in payload.iter_mut().enumerate() {
        *byte ^= mask[i % 4];
    }
    String::from_utf8(payload).ok()
}

async fn serve_socket(mut stream: TcpStream, mock: Shared) {
    stream
        .write_all(
            b"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\r\n",
        )
        .await
        .expect("handshake");
    while let Some(message) = client_frame(&mut stream).await {
        let request: Value = serde_json::from_str(&message).expect("JSON");
        let id = request["id"].clone();
        let method = request["method"].as_str().unwrap_or_default().to_owned();
        let expression = request["params"]["expression"].as_str().unwrap_or_default().to_owned();
        let value = {
            let mut mock = mock.lock().expect("lock");
            mock.calls.push(method.clone());
            match method.as_str() {
                "Page.reload" => {
                    mock.reloaded = true;
                    Value::Null
                }
                "Browser.setWindowBounds" => {
                    let state = request["params"]["bounds"]["windowState"].clone();
                    mock.calls.push(format!("state:{}:{}", request["params"]["windowId"], state));
                    Value::Null
                }
                "Runtime.evaluate" if expression.starts_with("!!window.__orcaLiminal") => {
                    json!(mock.reloaded)
                }
                "Runtime.evaluate" => mock.view.clone(),
                _ => Value::Null,
            }
        };
        if mock.lock().expect("lock").calls[0] == "Browser.getVersion" {
            let browser = matches!(
                method.as_str(),
                "Browser.getVersion" | "Target.createTarget" | "Target.attachToTarget"
            );
            assert_eq!(request["sessionId"] == "attached", !browser);
        }
        let result = if method == "Browser.getVersion" {
            json!({"product": "Chrome/159.0"})
        } else if method == "Target.createTarget" {
            assert_eq!(request["params"], json!({"url": "about:blank"}));
            json!({"targetId": "fresh"})
        } else if method == "Target.attachToTarget" {
            assert_eq!(request["params"], json!({"targetId": "fresh", "flatten": true}));
            json!({"sessionId": "attached"})
        } else if method == "Browser.getWindowForTarget" {
            json!({"windowId": 7, "bounds": {}})
        } else {
            json!({"result": {"type": "object", "value": value}})
        };
        if request["sessionId"] == "attached" {
            if method == "Page.navigate" {
                assert_eq!(request["params"]["url"], START);
            } else if method == "Page.addScriptToEvaluateOnNewDocument" {
                let script = request["params"]["source"].as_str().expect("script");
                assert!(script.starts_with(
                    "if (window === top && location.origin === 'https://liminaldid.com')"
                ));
            }
        }
        let answer = json!({"id": id, "result": result, "sessionId": request["sessionId"]});
        stream.write_all(&text_frame(&answer.to_string())).await.expect("answer");
        if expression.contains(".refresh()") && mock.lock().expect("lock").detach {
            let event =
                json!({"method":"Target.detachedFromTarget", "params":{"sessionId":"attached"}});
            stream.write_all(&text_frame(&event.to_string())).await.expect("detach");
        }
    }
}

async fn serve(listener: TcpListener, mock: Shared, url: &'static str) {
    loop {
        let Ok((mut stream, _)) = listener.accept().await else { return };
        let mock = Arc::clone(&mock);
        tokio::spawn(async move {
            let mut seen = Vec::new();
            let mut chunk = [0u8; 2048];
            while !seen.windows(4).any(|w| w == b"\r\n\r\n") {
                let Ok(got) = stream.read(&mut chunk).await else { return };
                if got == 0 {
                    return;
                }
                seen.extend_from_slice(&chunk[..got]);
            }
            let head = String::from_utf8_lossy(&seen).to_string();
            let path = head.split_whitespace().nth(1).unwrap_or("").to_owned();
            let body = match path.as_str() {
                "/json/version" => json!({"User-Agent": "Mozilla/5.0 Chrome/130.0 Edg/130.0"}),
                "/json/list" => json!([
                    {"type": "page", "id": "page-1", "url": url},
                    {"type": "page", "id": "other", "url": "https://example.org/"}
                ]),
                "/devtools/browser/approved" | "/devtools/page/page-1" => {
                    serve_socket(stream, mock).await;
                    return;
                }
                _ => {
                    let _ = stream.write_all(b"HTTP/1.1 404 No\r\nContent-Length: 0\r\n\r\n").await;
                    return;
                }
            }
            .to_string();
            let text = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(text.as_bytes()).await;
        });
    }
}

async fn made_up_port(view: Value, url: &'static str) -> (u16, Shared) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let port = listener.local_addr().expect("address").port();
    let mock: Shared = Arc::new(Mutex::new(Mock { view, ..Mock::default() }));
    tokio::spawn(serve(listener, Arc::clone(&mock), url));
    (port, mock)
}

#[test]
fn signed_readings_never_format_member_or_front_rows() {
    let reading = split(&signed_view()).expect("signed view");
    for description in [format!("{reading:?}"), format!("{reading:#?}")] {
        assert!(description.contains("Signed"));
        for field in ["Sage", "Kitty", "m1", "started_at", "member_id"] {
            assert!(!description.contains(field), "private window details in Debug");
        }
    }
}

fn signed_view() -> Value {
    json!({
        "ready": true,
        "at": 1,
        "members": [
            {"id": "m1", "name": "Sage", "aka": "Kitty, Nebula", "avatar_url": null,
             "color": "#d9b9f9", "currently_fronting": true, "presence_type": "fronting",
             "deleted_at": null},
            {"id": "m2", "name": "Alex", "aka": "", "avatar_url": null, "color": null,
             "currently_fronting": false, "presence_type": null, "deleted_at": null}
        ],
        "front": [{"member_id": "m1", "started_at": "2026-12-17T10:00:00+00:00"}]
    })
}

#[tokio::test]
async fn a_page_without_the_script_is_given_it_and_loaded_once_more() {
    let (port, mock) = made_up_port(signed_view(), "https://liminaldid.com/app").await;
    let reading = read_at(port).await.expect("read");
    let Reading::Signed { members, front } = reading else { panic!("not signed in: {reading:?}") };
    assert_eq!(members.as_array().expect("list").len(), 2);
    assert_eq!(front.as_array().expect("list").len(), 1);
    let calls = mock.lock().expect("lock").calls.clone();
    // Edge needs Page enabled before registration. No other commands besides evaluation.
    let setup: Vec<_> =
        calls.iter().map(String::as_str).filter(|c| *c != "Runtime.evaluate").collect();
    assert_eq!(setup, ["Page.enable", "Page.addScriptToEvaluateOnNewDocument", "Page.reload"]);
}

#[tokio::test]
async fn a_page_that_has_the_script_is_not_loaded_again() {
    let (port, mock) = made_up_port(signed_view(), "https://liminaldid.com/app").await;
    mock.lock().expect("lock").reloaded = true;
    assert!(matches!(read_at(port).await, Ok(Reading::Signed { .. })));
    assert!(!mock.lock().expect("lock").calls.iter().any(|c| c == "Page.reload"));
}

#[tokio::test]
async fn a_page_that_has_made_no_requests_is_not_yet_signed_in() {
    let (port, mock) = made_up_port(
        json!({"ready": false, "members": [], "front": []}),
        "https://liminaldid.com/",
    )
    .await;
    mock.lock().expect("lock").reloaded = true;
    // A short wait for the page's requests would be 25 seconds: the made-up page says at once
    // that nothing is there, and the reading waits no longer than its patience.
    let started = std::time::Instant::now();
    let reading = tokio::time::timeout(Duration::from_secs(40), read_at(port)).await;
    assert!(matches!(reading, Ok(Ok(Reading::NotYet))));
    assert!(started.elapsed() < Duration::from_secs(40));
}

#[tokio::test]
async fn a_port_with_no_page_of_the_site_is_not_the_window() {
    let (port, _) = made_up_port(signed_view(), "https://example.org/").await;
    assert!(read_at(port).await.is_err());
}

#[tokio::test]
async fn the_window_is_minimized_and_brought_back_by_its_own_id() {
    let (port, mock) = made_up_port(signed_view(), "https://liminaldid.com/app").await;
    window_state_at(port, "minimized").await.expect("minimized");
    window_state_at(port, "normal").await.expect("shown");
    let calls = mock.lock().expect("lock").calls.clone();
    assert!(calls.contains(&"state:7:\"minimized\"".to_owned()), "{calls:?}");
    assert!(calls.contains(&"state:7:\"normal\"".to_owned()), "{calls:?}");
    assert!(!calls.iter().any(|c| c == "Page.reload"));
}

#[test]
fn the_script_reads_no_storage_cookie_or_header() {
    for forbidden in [
        "localStorage",
        "sessionStorage",
        "document.cookie",
        "indexedDB",
        "headers",
        "Authorization",
    ] {
        assert!(!TAP.contains(forbidden), "{forbidden}");
    }
    assert!(TAP.is_ascii());
    // It sends nothing: no request of its own except the page's own, repeated.
    assert!(
        !TAP.contains("XMLHttpRequest")
            && !TAP.contains("sendBeacon")
            && !TAP.contains("WebSocket")
    );
}

#[test]
fn the_window_starts_with_its_own_profile_and_a_loopback_port() {
    let arguments = arguments().expect("arguments");
    assert!(arguments.contains(&format!("--remote-debugging-port={PORT}")));
    assert!(arguments.iter().any(|a| a.starts_with("--user-data-dir=") && a.ends_with("liminal")));
    assert!(arguments.contains(&"--app=https://liminaldid.com/app".to_owned()));
    // The port is the one of no player.
    assert!(![43123, 43124, 43125].contains(&PORT));
}

#[test]
fn the_two_lists_are_taken_out_of_the_page_answer() {
    assert!(matches!(split(&signed_view()), Some(Reading::Signed { .. })));
    assert_eq!(split(&json!({"members": [], "front": []})), Some(Reading::NotYet));
    assert_eq!(split(&json!({"members": "no", "front": []})), None);
    assert_eq!(split(&Value::Null), None);
}

#[test]
fn chrome_requires_a_supported_installation_and_a_local_browser_endpoint() {
    assert_eq!(endpoint("4567\n/devtools/browser"), Some((4567, "")));
    assert!(!supported(None) && !supported(Some(143)));
    assert!(supported(Some(144)) && supported(Some(159)));
    assert_eq!(endpoint("4567\r\n/devtools/browser/test-id\r\n"), Some((4567, "test-id")));
    for text in [
        "",
        "0\n/devtools/browser/id",
        "65536\n/devtools/browser/id",
        "123\n/devtools/page/tab",
        "123\nws://example.org/id",
        "123\n/devtools/browser/abc/def",
        "123\n/devtools/browser/id\nx",
    ] {
        assert!(endpoint(text).is_none());
    }
}

#[tokio::test]
async fn chrome_decline_opens_nothing_and_approval_uses_only_the_new_tab() {
    let (port, mock) = made_up_port(signed_view(), "https://example.org/").await;
    assert!(ChromeTab::request_at(port, "denied").await.is_err());
    assert!(mock.lock().expect("lock").calls.is_empty());
    let mut tab = ChromeTab::request_at(port, "approved").await.expect("approve");
    assert!(matches!(tab.read().await, Ok(Reading::Signed { .. })));
    tab.wait(Duration::from_millis(20)).await.expect("still open");
    drop(tab);
    let calls = mock.lock().expect("lock").calls.clone();
    assert_eq!(
        calls,
        [
            "Browser.getVersion",
            "Target.createTarget",
            "Target.attachToTarget",
            "Page.enable",
            "Page.addScriptToEvaluateOnNewDocument",
            "Page.navigate",
            "Runtime.evaluate",
            "Runtime.evaluate"
        ]
    );
}

#[tokio::test]
async fn closing_the_chrome_tab_ends_the_wait_before_the_next_read() {
    let (port, mock) = made_up_port(signed_view(), "https://example.org/").await;
    mock.lock().expect("lock").detach = true;
    let mut tab = ChromeTab::request_at(port, "approved").await.expect("approve");
    assert!(matches!(tab.read().await, Ok(Reading::Signed { .. })));
    let result =
        tokio::time::timeout(Duration::from_secs(2), tab.wait(Duration::from_secs(300))).await;
    assert_eq!(result, Ok(Err(AttachError::Closed)));
}

#[test]
#[ignore = "requires a local Google Chrome installation, no browser connection"]
fn live_liminal_chrome_installation() {
    assert!(chrome_supported(), "no verified Chrome 144 or later");
}

#[test]
fn private_liminal_window_keeps_the_saved_sign_in_separate() {
    let local = PathBuf::from("Local Data");
    let expected = local.join("org.watchthelight.orca").join("liminal-private");
    for (exe, flag) in [("msedge.exe", "--inprivate"), ("chrome.exe", "--incognito")] {
        let args = private_arguments(&local, &PathBuf::from(exe));
        assert!(args.contains(&flag.to_owned()));
        assert!(args.contains(&format!("--user-data-dir={}", expected.display())));
        assert!(args.contains(&format!("--remote-debugging-port={PORT}")));
        assert!(args.contains(&format!("--app={START}")));
    }
}

#[test]
fn chrome_launch_keeps_the_port_and_sign_in_in_orcas_own_profile() {
    let local = PathBuf::from("Local Data");
    let (file, args) = chrome_arguments(&local);
    let profile = local.join("org.watchthelight.orca").join("liminal-chrome");
    assert_eq!(file, profile.join("DevToolsActivePort"));
    assert_eq!(args[0], format!("--user-data-dir={}", profile.display()));
    assert!(args.iter().any(|arg| arg == "--remote-debugging-port=0"));
    assert!(!args.iter().any(|arg| arg.contains("Google") || arg.contains("profile-directory")));
}

#[tokio::test]
#[ignore = "opens the separate Chrome profile and leaves its Liminal tab open"]
async fn live_liminal_separate_chrome_opens() {
    let chrome = chrome_program().expect("Chrome 144 or later");
    let local = PathBuf::from(std::env::var_os("LOCALAPPDATA").expect("local data"));
    let mut tab = ChromeTab::launch(&chrome, &local).await.expect("open Liminal in Chrome");
    for _ in 0..30 {
        let ready = tab.0.evaluate(
            "location.origin === 'https://liminaldid.com' && window.__orcaLiminal?.version === 2",
            ASK,
        ).await;
        if ready == Ok(Value::Bool(true)) {
            return;
        }
        tokio::time::sleep(STEP).await;
    }
    panic!("Liminal reader missing in the new tab");
}
