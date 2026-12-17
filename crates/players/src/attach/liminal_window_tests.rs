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
        let result = if method == "Browser.getWindowForTarget" {
            json!({"windowId": 7, "bounds": {}})
        } else {
            json!({"result": {"type": "object", "value": value}})
        };
        let answer = json!({"id": id, "result": result});
        stream.write_all(&text_frame(&answer.to_string())).await.expect("answer");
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
                _ if path.starts_with("/devtools/page/page-1") => {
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
    assert_eq!(calls.iter().filter(|c| *c == "Page.addScriptToEvaluateOnNewDocument").count(), 1);
    assert_eq!(calls.iter().filter(|c| *c == "Page.reload").count(), 1);
    // Nothing but those and Runtime.evaluate was asked: no cookies, no storage, no network log.
    for call in &calls {
        assert!(
            matches!(
                call.as_str(),
                "Runtime.evaluate" | "Page.reload" | "Page.addScriptToEvaluateOnNewDocument"
            ),
            "{call}"
        );
    }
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
