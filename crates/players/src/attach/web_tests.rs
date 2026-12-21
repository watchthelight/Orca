// <wtl> project: orca | file: crates/players/src/attach/web_tests.rs | author: watchthelight </wtl>
//! A local stand-in for a web player. No account, music service or everyday profile.

use super::*;
use std::process::{Child, Command, Stdio};
use tokio::time::{sleep, timeout};

struct Browser {
    child: Child,
    folder: PathBuf,
}

impl Drop for Browser {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        if self.folder.parent() == Some(std::env::temp_dir().as_path()) {
            let _ = std::fs::remove_dir_all(&self.folder);
        }
    }
}

async fn wait_page(target: &Target) -> String {
    for _ in 0..100 {
        if let Ok(id) = page_of(target).await {
            return id;
        }
        sleep(Duration::from_millis(50)).await;
    }
    panic!("local player did not open");
}

#[tokio::test]
#[ignore = "opens headless Edge or Chrome with a fresh temporary profile"]
async fn youtube_music_restart_leaves_the_other_tab_playing() {
    timeout(Duration::from_secs(30), check_restart()).await.expect("local restart");
}

async fn check_restart() {
    let provider = ProviderKind::YoutubeMusic;
    let program = program_path(provider).expect("browser installed");
    let folder = std::env::temp_dir().join(format!("orca-test-web-{}", std::process::id()));
    std::fs::create_dir(&folder).expect("fresh test folder");
    let file = folder.join("orca-player-test.html");
    std::fs::write(&file, "<title>Orca test player</title>").expect("fixture");
    let child = Command::new(program)
        .arg(format!("--user-data-dir={}", folder.display()))
        .args([
            "--remote-debugging-port=0",
            "--headless=new",
            "--disable-background-networking",
            "--mute-audio",
            "--no-first-run",
            "--no-default-browser-check",
            "--autoplay-policy=no-user-gesture-required",
        ])
        .arg(file)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("start disposable browser");
    let browser = Browser { child, folder };
    let port_file = browser.folder.join("DevToolsActivePort");
    let port: u16 = loop {
        if let Some(port) =
            std::fs::read_to_string(&port_file).ok().and_then(|s| s.lines().next()?.parse().ok())
        {
            break port;
        }
        sleep(Duration::from_millis(50)).await;
    };
    let test = Target {
        port,
        page: "file:///",
        page_end: "/orca-player-test.html",
        ..target(provider).expect("web player")
    };
    let first = wait_page(&test).await;
    let mut player = cdp::Page::open(port, &first).await.expect("player tab");
    let wait = Duration::from_secs(3);
    let url = player
        .evaluate("localStorage.setItem('test', 'kept'); location.href", wait)
        .await
        .expect("test marker");
    let mut other = cdp::Page::open_browser(port).await.expect("test browser");
    other.new_tab().await.expect("unrelated tab");
    // No source is connected to the speakers. A running audio clock tells
    // us that the unrelated tab survived without a pause or a reload.
    let clock = "window.clock = new AudioContext(); clock.resume().then(() => clock.currentTime)";
    let before = other.evaluate(clock, wait).await.expect("silent clock").as_f64().expect("time");
    on_show(provider, &mut player).await;
    assert_eq!(
        player.evaluate("document.visibilityState", wait).await.expect("visibility"),
        "visible"
    );
    drop(player);
    close_web_page(&test).await.expect("close the player");
    sleep(Duration::from_millis(400)).await;
    let after = other
        .evaluate("clock.state === 'running' && clock.currentTime", wait)
        .await
        .expect("unrelated tab still open")
        .as_f64()
        .expect("clock still running");
    assert!(after > before);
    assert!(matches!(page_of(&test).await, Err(AttachError::Wrong(_))));
    let mut reopened = cdp::Page::open_browser(port).await.expect("same browser");
    reopened.new_tab().await.expect("new tab");
    reopened.navigate(url.as_str().expect("local address")).await.expect("reopen");
    let second = wait_page(&test).await;
    assert_ne!(first, second);
    let mut player = cdp::Page::open(port, &second).await.expect("replacement");
    assert_eq!(
        player.evaluate("localStorage.getItem('test')", wait).await.expect("marker"),
        "kept"
    );
    let mut end = cdp::Page::open_browser(port).await.expect("test browser");
    end.close_browser().await.expect("end test");
    sleep(Duration::from_millis(500)).await;
}
